//! Decision support: expose opportunities, then replay the agent's proposed builds.
use crate::lab::{
    Cli, Failure, analyze, build_input,
    common::{fmt_number, status_id_label},
    prepare_axis, run_simulation,
};
use std::{fmt::Write, path::PathBuf};
use xaihi_lab::*;

#[derive(clap::Args, Default, PartialEq)]
pub(crate) struct Pool {
    /// Available operator IDs (comma separated); omit for all
    #[arg(long, value_delimiter = ',')]
    roster: Vec<String>,
    /// Owned gear IDs, repeated for multiple copies; use - for none
    #[arg(long, value_delimiter = ',')]
    gear: Vec<String>,
}

impl Pool {
    fn validate(&self, p: &Program) -> Result<(), Failure> {
        for id in &self.roster {
            if p.operator_index(id).is_none() {
                return Err(Failure::input(format!(
                    "unknown roster ID {id} in {}",
                    p.pack_id
                )));
            }
        }
        for id in &self.gear {
            if p.gear_index(id).is_none() && !(id == "-" && self.gear.len() == 1) {
                return Err(Failure::input(format!(
                    "unknown gear ID {id} in {}",
                    p.pack_id
                )));
            }
        }
        Ok(())
    }
    fn allows(&self, id: &String) -> bool {
        self.roster.is_empty() || self.roster.contains(id)
    }
}

pub(crate) fn pool(p: &Program, opts: &Pool) -> Result<String, Failure> {
    opts.validate(p)?;
    let mut out = format!(
        "pack={} fps={} targets={}\nPotential sources only; verify queue, main, resources and windows by simulation.\n",
        p.pack_id,
        p.fps,
        p.enemies
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>()
            .join(",")
    );
    for i in &p.timeline {
        writeln!(
            out,
            "absolute [{},{}) lock-inputs={} cooldown={}% windows={}%",
            i.start, i.end, i.lock_inputs, i.cooldown_percent, i.window_percent
        )
        .unwrap();
    }
    let candidates: Vec<_> = p.operators.iter().filter(|o| opts.allows(&o.id)).collect();
    for op in &candidates {
        writeln!(
            out,
            "{} {} element={} role={} attack={}",
            op.id,
            op.name,
            op.element.as_deref().unwrap_or("-"),
            op.profession.as_deref().unwrap_or("-"),
            op.attack
        )
        .unwrap();
        for a in op.actions.iter().flatten() {
            write!(
                out,
                "  {} duration={} cd={} sp={} energy={}",
                a.code,
                a.total_duration(),
                a.cooldown_frames,
                a.cost_sp,
                a.cost_energy
            )
            .unwrap();
            if let Some(req) = a.requirement {
                let (label, frames) = crate::lab::action_facts::requirement_facts(p, req);
                let mut sources = Vec::new();
                for source in &candidates {
                    for action in source.actions.iter().flatten() {
                        let possible =
                            action
                                .segments
                                .iter()
                                .flat_map(|s| &s.hits)
                                .any(|hit| match req {
                                    ActionRequirement::MainFinalStrike { .. } => hit.final_strike,
                                    ActionRequirement::EnemyStacksReached { status, .. } => {
                                        hit.statuses.iter().any(|s| {
                                            s.target == EffectTarget::Enemy && s.status == status
                                        })
                                    }
                                    ActionRequirement::AllyComboHit { .. } => {
                                        source.id != op.id && action.code == ActionCode::E
                                    }
                                });
                        if possible {
                            sources.push(format!("{}.{}", source.id, action.code));
                        }
                    }
                }
                write!(
                    out,
                    " requires={label} window={frames} possible={}",
                    if sources.is_empty() {
                        "none".into()
                    } else {
                        sources.join(",")
                    }
                )
                .unwrap();
            }
            for h in a.segments.iter().flat_map(|s| &s.hits) {
                if let Some(id) = h.consume_enemy {
                    write!(out, " consume-enemy={}", status_id_label(p, id)).unwrap();
                }
                if h.energy_gain != 0. || h.team_energy_gain != 0. || h.sp_gain != 0 {
                    write!(
                        out,
                        " hit-gain(sp={},self={},team={})",
                        h.sp_gain, h.energy_gain, h.team_energy_gain
                    )
                    .unwrap();
                }
            }
            out.push('\n');
        }
    }
    for g in &p.gear {
        if !opts.gear.is_empty() && !opts.gear.contains(&g.id) {
            continue;
        }
        write!(
            out,
            "gear {} {} flat={} percent={}",
            g.id, g.name, g.attack_flat, g.attack_percent
        )
        .unwrap();
        for cd in &g.cooldown_deltas {
            write!(out, " {}.cd={:+}", cd.action, cd.delta_frames).unwrap();
        }
        out.push('\n');
        out.push_str(&analyze::effects::gear_rule(p, g));
    }
    Ok(out)
}

#[derive(clap::Args)]
pub(crate) struct Evaluation {
    /// Repeat --axis for each proposed build or rotation
    #[arg(long, required = true)]
    axis: Vec<PathBuf>,
    #[command(flatten)]
    limits: Limits,
}

mod limits;
use limits::Check;
pub(crate) use limits::{Limits, Round};

fn assess(input: &SimInput<'_>, r: &SimResult, o: &Limits) -> String {
    let (build, mut issues) = o.build(input);
    let (used, expired) = analyze::combo_totals(input, r);
    let Check {
        issues: dynamic,
        switches,
        finish,
        gap,
        ..
    } = Round::single(r, used).check(r, o);
    issues.extend(dynamic);
    let damage: f64 = r
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Hit { damage, .. } => Some(damage),
            _ => None,
        })
        .sum();
    let end = r.snapshots.last().unwrap();
    let poise = input.program.enemy(input.enemy).unwrap().poise - end.enemy.poise;
    format!(
        "{} {} switches={switches} poise-loss={poise} inputs={} min-gap={} finish={} combos-used={} expired={} end-sp={} damage={}{}",
        if issues.is_empty() { "PASS" } else { "FAIL" },
        build.join(" "),
        r.commands.len(),
        gap.map_or("n/a".into(), |g| g.to_string()),
        finish,
        used,
        expired,
        end.sp,
        fmt_number(damage),
        if issues.is_empty() {
            String::new()
        } else {
            format!(" reasons={}", issues.join(", "))
        }
    )
}

pub(crate) fn evaluate(cli: &Cli, o: &Evaluation) -> Result<(), Failure> {
    let mut baseline = None;
    let mut rows = Vec::new();
    for path in &o.axis {
        let (p, a) = prepare_axis(cli, path)?;
        o.limits.validate(&p, a.explicit_ids)?;
        if a.end_frame.0 == 0 {
            return Err(Failure::input("empty horizon"));
        }
        let key = (
            p,
            a.enemy,
            a.end_frame,
            a.initial_sp,
            a.slots.each_ref().map(|s| s.initial_energy),
        );
        if baseline.as_ref().is_some_and(|b| *b != key) {
            return Err(Failure::input(
                "use the same pack, enemy, end and initial resources per slot",
            ));
        }
        let p = &baseline.get_or_insert(key).0;
        let input = build_input(p, a, RandomMode::Expected);
        let r = run_simulation(&input, |f| f.0 + 1 == input.end_frame.0)?;
        rows.push(format!(
            "{} main={} {}",
            path.display(),
            input.main,
            assess(&input, &r, &o.limits)
        ));
    }
    let (p, enemy, end, sp, energy) = baseline.unwrap();
    println!(
        "pack={} enemy={} frames={} fps={} initial-sp={} energy={energy:?} expected; simplified damage; spacing counts simulated starts, not physical inputs",
        p.pack_id,
        p.enemy(enemy).unwrap().id,
        end,
        p.fps,
        sp
    );
    for row in rows {
        println!("{row}");
    }
    Ok(())
}
