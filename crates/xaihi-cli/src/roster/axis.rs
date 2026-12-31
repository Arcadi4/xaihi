//! Compile a single, editable rotation. No combat rules or implicit input timing.
use super::{Failure, Groups, Roster, inventory, loadout, sheet};
mod schedule;
mod syntax;
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    fs, io,
    path::{Path, PathBuf},
};
use syntax::{Diagnostic, Program, error, parse};
use xaihi_pack::{
    relations::{Provider, Team},
    xaip::View,
};

pub(super) const FPS: u32 = 30;

#[derive(clap::Args)]
pub(crate) struct Options {
    /// UTF-8 axis source or - for stdin
    input: PathBuf,
    #[arg(long)]
    cache: Option<PathBuf>,
    /// Require the four names to be in the user's shared operator roster
    #[arg(long)]
    owned: bool,
    /// Create a .json or .html sheet. Use - to include the sheet in the JSON response
    #[arg(long)]
    emit: Option<PathBuf>,
}

fn build<'a>(
    program: &'a Program<'a>,
    roster: &'a Roster,
    owned: bool,
    warnings: &mut Vec<Value>,
) -> Result<sheet::Sheet<'a>, Diagnostic> {
    let line = program.team_line;
    let known = roster.cards.iter().map(|c| c.name.as_str()).collect();
    let held = inventory::Inventory::selection(owned)
        .read_or_edit(&known)
        .map_err(|e| error(line, "E_OWNED", e.message))?;
    let mut groups = Groups::new();
    for name in &program.team {
        if !known.contains(name.as_str()) {
            return Err(error(
                line,
                "E_TEAM",
                inventory::unknown(&BTreeSet::from([name.as_str()]), &known),
            ));
        }
        if held.as_ref().is_some_and(|set| !set.contains_key(name)) {
            return Err(error(line, "E_OWNED", format!("未持有 {name}")));
        }
        for c in roster.cards.iter().filter(|c| c.name == *name) {
            groups.entry(&c.name).or_default().push(c);
        }
    }
    let mut kits = HashMap::new();
    for g in &program.gear {
        if g.spec.contains('/') {
            loadout::resolve(&mut kits, g.spec, &roster.gear, &groups)
                .map_err(|e| error(g.line, "E_GEAR", e.message))?;
        } else {
            let kit = loadout::auto(g.spec, &g.pieces, &roster.gear, &groups, g.line)
                .map_err(|(n, e)| error(n, "E_GEAR", e))?;
            if kits.insert(g.spec.to_owned(), kit).is_some() {
                return Err(error(g.line, "E_GEAR", "重复配装"));
            }
        }
    }
    let members = sheet::members(&program.team, &groups, &mut kits, held.as_ref())
        .map_err(|e| error(line, "E_TEAM", e.message))?;
    let steps = schedule::expand(program, &members, &groups, warnings)?;
    Ok(sheet::Sheet {
        schema: "xaihi.team.v1",
        data_version: &roster.version,
        simulated: false,
        main_slot: 1,
        members,
        steps,
        tip: program.tip,
        period_frames: Some(program.period),
        combo_priority: &program.combo_priority,
    })
}

// Only suggest providers whose input was requested earlier. The backend decides
// whether any hit, state or window actually existed, including across cycles.
fn explain(
    program: &Program,
    plan: &sheet::Sheet,
    roster: &Roster,
    mut warnings: Vec<Value>,
) -> Result<Value, Failure> {
    let team = Team::from_records(
        roster
            .cards
            .iter()
            .filter(|c| program.team.contains(&c.name))
            .map(|c| (c, c.skills.as_str())),
        false,
    )
    .map_err(|e| Failure::input(e.to_string()))?;
    let combos = team.combos();
    let pending = plan.steps.iter().filter(|s| s.wait.is_some()).count();
    let combos_requested = plan
        .steps
        .iter()
        .filter(|s| s.action == "连携" && !s.situational)
        .count();
    let fixed = plan.steps.iter().filter(|s| !s.situational).count();
    for flag in &program.expect {
        let impossible = flag
            .strip_prefix("--min-combos=")
            .and_then(|v| v.parse::<u64>().ok())
            .is_some_and(|n| n > combos_requested as u64)
            || flag
                .strip_prefix("--max-inputs=")
                .and_then(|v| v.parse::<usize>().ok())
                .is_some_and(|n| n < fixed);
        if impossible {
            let key = flag.split('=').next().unwrap().trim_start_matches('-');
            let line = program
                .expect_lines
                .get(key)
                .copied()
                .or(program.expect_line);
            warnings.push(json!({"line":line,"code":"W_EXPECT","condition":flag,"inputs":fixed,"comboInputs":combos_requested,"message":"每轮固定输入数量与验收条件冲突，择机动作不参与回放。"}));
        }
    }
    let mut steps = Vec::new();
    let bases = schedule::bases(program, &plan.steps);
    for (i, step) in plan.steps.iter().enumerate() {
        let (line, frame) = (step.source_line, schedule::frame(step));
        let name = plan.members[step.slot - 1].name;
        let mut record = json!({"line":line,"frame":frame,"actor":name,"action":step.action});
        if let Some(base) = bases[i] {
            record["relativeToStep"] = json!(base + 1);
        }
        if let Some(wait) = &step.wait {
            record["wait"] = wait.clone();
        }
        if let Some(part) = step.segment {
            record["segment"] = json!(part);
        }
        if let Some(key) = &step.skill_id {
            record["skillId"] = json!(key);
        } else if step.segment.is_some() {
            record["skillIds"] = json!(step.source_skill_ids);
        }
        if step.action == "连携" {
            let earlier = |items: &[&Provider]| -> Vec<usize> {
                plan.steps[..i]
                    .iter()
                    .filter(|prior| {
                        !prior.situational
                            && schedule::frame(prior)
                                .zip(frame)
                                .is_none_or(|(prev, now)| prev < now)
                            && items.iter().any(|p| {
                                p.source.name == plan.members[prior.slot - 1].name
                                    && sheet::ACTIONS.get(p.source.kind as usize)
                                        == Some(&prior.action)
                                    && prior
                                        .skill_id
                                        .as_deref()
                                        .is_none_or(|id| p.source.ids.iter().any(|s| s == id))
                            })
                    })
                    .filter_map(|s| s.source_line)
                    .collect()
            };
            let mut gates = Vec::new();
            let mut covered = false;
            for combo in combos.iter().filter(|c| {
                c.source.name == name
                    && step
                        .skill_id
                        .as_deref()
                        .is_none_or(|id| c.source.ids.iter().any(|s| s == id))
            }) {
                let alternatives: Vec<_> = combo
                    .alternatives
                    .iter()
                    .map(|a| {
                        let missing = a.missing_for(|p| !earlier(&[p]).is_empty());
                        covered |= missing.is_empty();
                        json!({"event":a.condition.event, "triggerLines":earlier(&a.triggers),
                        "stateLines":earlier(&a.prerequisites), "missingInTeam":a.missing,
                        "missingEarlier":missing})
                    })
                    .collect();
                let gate = json!({"requires":combo.trigger,"mode":combo.source.mode,"alternatives":alternatives});
                if !gates.contains(&gate) {
                    gates.push(gate)
                }
            }
            if !covered && !step.situational {
                warnings.push(json!({"line":line,"code":"W_COMBO",
                    "message":"未识别完整的前置来源。请检查更早的动作、外部事件或跨轮状态。"}));
            }
            record["conditions"] = json!(gates);
        }
        steps.push(record);
    }
    let mut gear = Vec::new();
    let mut unassigned = Vec::new();
    let mut filled = 0;
    let mut pending_gear = 0;
    for m in &plan.members {
        let Some(g) = program
            .gear
            .iter()
            .find(|g| g.spec.split('/').next().map(str::trim) == Some(m.name))
        else {
            unassigned.push(m.name);
            continue;
        };
        let kit = m.loadout.unwrap_or([None; 5]);
        let empty: Vec<_> = loadout::LABELS
            .into_iter()
            .zip(kit)
            .filter_map(|(name, item)| item.is_none().then_some(name))
            .collect();
        filled += kit.len() - empty.len();
        let auto = g.auto;
        if auto {
            pending_gear += empty.len();
        }
        let mut types = roster
            .cards
            .iter()
            .filter(|c| c.name == m.name)
            .map(|c| c.weapon);
        let weapon = types.next().filter(|id| types.all(|t| t == *id));
        gear.push(json!({"actor":m.name,"weaponType":weapon,"line":g.line,
            "auto":auto,"empty":empty,"build":loadout::inspect(&kit)}));
    }
    let total = plan.members.len() * loadout::LABELS.len();
    Ok(
        json!({"schema":"xaihi.compile.v1","ok":true,"simulated":false,"version":roster.version,
        "rank":roster.rank,"team":program.team,"teamLine":program.team_line,"unassigned":unassigned,"fps":FPS,"period":program.period,"steps":steps,"gear":gear,
        "comboPriority":program.combo_priority,
        "equipment":{"filled":filled,"total":total,"pending":pending_gear,"complete":filled==total},
        "defaultOptimize":program.optimize.is_none(),
        "optimize":program.optimize.or((pending_gear>0).then_some("damage")),
        "warnings":warnings,"pendingEvents":pending,"incomplete":team.incomplete,"expect":program.expect,"expectLine":program.expect_line,"expectLines":program.expect_lines,
        "note":"静态检查。行号只表示本轮更早的候选输入，空列表不能证明无解。未验证命中、资源、窗口或装备触发。"}),
    )
}

pub(crate) fn run(opts: &Options, bundle: Option<&Path>) -> Result<(), Failure> {
    let input = &opts.input;
    let text = if input == Path::new("-") {
        io::read_to_string(io::stdin().lock())
    } else {
        fs::read_to_string(input)
    }
    .map_err(|e| Failure::input(format!("{}: {e}", input.display())))?;
    let locate = |d: Diagnostic| {
        Failure::input(format!(
            "{}:{}: {} {}",
            input.display(),
            d.line,
            d.code,
            d.message
        ))
    };
    let program = parse(&text).map_err(locate)?;
    let roster = super::read(bundle, opts.cache.as_deref(), View::Sheet)?;
    let mut warnings = Vec::new();
    let plan = build(&program, &roster, opts.owned, &mut warnings).map_err(locate)?;
    let mut result = explain(&program, &plan, &roster, warnings)?;
    if let Some(path) = &opts.emit {
        if path == Path::new("-") {
            result["sheet"] = json!(plan);
            if result["equipment"]["pending"] != 0 {
                let mut pool: Vec<_> = roster.gear.iter().collect();
                pool.sort_unstable_by_key(|item| &item.id);
                result["gearPool"] = json!(pool);
                result["sheet"]["pendingEquipment"] = result["equipment"]["pending"].clone();
            }
        } else {
            if result["equipment"]["pending"] != 0 {
                return Err(locate(error(
                    program.gear.iter().find(|g| g.auto).unwrap().line,
                    "E_PENDING",
                    "auto 尚未选定装备，请用 xaihi run --sheet 或 --lock 导出",
                )));
            }
            if let Some(s) = plan.steps.iter().find(|s| s.wait.is_some()) {
                return Err(locate(error(
                    s.source_line.unwrap(),
                    "E_PENDING",
                    "事件时点待求解，请用 xaihi run --project 或 --sheet 导出",
                )));
            }
            sheet::save(path, &plan)?;
            result["output"] = json!(path);
        }
    }
    println!("{result}");
    Ok(())
}

/// Build the same static sheet as compile, without exporting or simulating it.
pub(super) fn preview(text: &str, roster: &Roster) -> Result<Value, String> {
    let locate = |d: Diagnostic| format!("第 {} 行 · {}", d.line, d.message);
    let program = parse(text).map_err(locate)?;
    let plan = build(&program, roster, false, &mut Vec::new()).map_err(locate)?;
    Ok(json!(plan))
}
