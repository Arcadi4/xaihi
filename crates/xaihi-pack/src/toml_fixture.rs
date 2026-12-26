use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;
use xaihi_lab::{
    ACTION_COUNT, ActionCode, ActionDef, ActionRequirement, ClockDomain, CooldownDeltaDef,
    CritSpec, EffectTarget, EnemyDef, GearDef, HitDef, OperatorDef, Program, ReactionDef, SetDef,
    SpRegen, StackPolicy, StatusApplyDef, StatusDef, StatusId,
};

use crate::PackError;

fn default_one() -> u32 {
    1
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureInterval {
    start: u32,
    end: u32,
    #[serde(default)]
    lock_inputs: bool,
    #[serde(default = "normal_rate")]
    cooldown_percent: u32,
    #[serde(default = "normal_rate")]
    window_percent: u32,
}
fn normal_rate() -> u32 {
    100
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureProgram {
    #[serde(default)]
    timeline: Vec<FixtureInterval>,
    schema: u32,
    pack_id: String,
    fps: u32,
    #[serde(default)]
    operators: Vec<FixtureOperator>,
    #[serde(default)]
    statuses: Vec<FixtureStatus>,
    #[serde(default)]
    reactions: Vec<FixtureReaction>,
    #[serde(default)]
    gear: Vec<FixtureGear>,
    #[serde(default)]
    enemies: Vec<FixtureEnemy>,
    #[serde(default)]
    sets: Vec<FixtureSet>,
    #[serde(default)]
    team_sp_max: Option<i64>,
    #[serde(default)]
    team_sp_regen: Option<FixtureSpRegen>,
    #[serde(default)]
    provenance: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureSpRegen {
    amount: i64,
    every_frames: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureOperator {
    id: String,
    name: String,
    #[serde(default)]
    rarity: Option<u8>,
    #[serde(default)]
    element: Option<String>,
    #[serde(default)]
    profession: Option<String>,
    #[serde(default)]
    weapon_type: Option<String>,
    attack: f64,
    #[serde(default)]
    energy_max: Option<f64>,
    #[serde(default)]
    actions: Vec<FixtureAction>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureAction {
    code: String,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    trigger: Option<String>,
    #[serde(default)]
    trigger_window_frames: Option<u32>,
    trigger_status: Option<String>,
    trigger_stacks: Option<u32>,
    #[serde(default)]
    clock: Option<String>,
    #[serde(default)]
    cooldown_clock: Option<String>,
    #[serde(default)]
    cooldown_frames: u32,
    #[serde(default)]
    cost_sp: i64,
    #[serde(default)]
    cost_energy: f64,
    #[serde(default)]
    segments: Vec<FixtureSegment>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureSegment {
    duration: u32,
    #[serde(default)]
    hits: Vec<FixtureHit>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureHit {
    at: u32,
    coeff: f64,
    #[serde(default)]
    poise: f64,
    #[serde(default)]
    sp_gain: i64,
    #[serde(default)]
    energy_gain: f64,
    #[serde(default)]
    team_energy_gain: f64,
    #[serde(default)]
    crit_rate: f64,
    #[serde(default)]
    crit_damage: f64,
    #[serde(default)]
    statuses: Vec<FixtureStatusApply>,
    consume_enemy: Option<String>,
    #[serde(default)]
    final_strike: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureStatusApply {
    status: String,
    stacks: u32,
    #[serde(default)]
    target: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureStatus {
    #[serde(default)]
    attack_flat: f64,
    #[serde(default)]
    attack_percent: f64,
    id: String,
    name: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default = "default_one")]
    max_stacks: u32,
    #[serde(default)]
    stack_policy: Option<String>,
    duration_frames: u32,
    #[serde(default)]
    clock: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureReaction {
    id: String,
    trigger_tag: String,
    threshold: u32,
    consume: u32,
    result_status: String,
    #[serde(default = "default_one")]
    result_stacks: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureTrigger {
    requires_status: Option<String>,
    #[serde(default)]
    energy_gain: f64,
    action: String,
    source: String,
    status: String,
    #[serde(default)]
    cooldown: u32,
    #[serde(default)]
    once_per_cast: bool,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureGear {
    trigger: Option<FixtureTrigger>,
    id: String,
    name: String,
    #[serde(default)]
    cooldown_deltas: Vec<FixtureCooldownDelta>,
    #[serde(default)]
    attack_flat: f64,
    #[serde(default)]
    attack_percent: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureCooldownDelta {
    action: String,
    delta_frames: i32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureEnemy {
    id: String,
    name: String,
    hp: f64,
    poise: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FixtureSet {
    id: String,
    name: String,
    #[serde(default)]
    members: Vec<String>,
    #[serde(default)]
    effect_summary: String,
}

pub fn load_toml_fixture(path: &Path) -> Result<Program, PackError> {
    let text = fs::read_to_string(path).map_err(|error| {
        PackError::new(format!("cannot read pack file {}: {error}", path.display()))
    })?;
    parse_toml_program(&text)
        .map_err(|error| PackError::new(format!("{}: {}", path.display(), error.message)))
}

pub fn parse_toml_program(text: &str) -> Result<Program, PackError> {
    let fixture: FixtureProgram = toml::from_str(text)
        .map_err(|error| PackError::new(format!("invalid dev pack TOML: {error}")))?;
    convert_fixture(fixture)
}

pub(crate) fn parse_json_program(text: &str) -> Result<Program, PackError> {
    let fixture = serde_json::from_str(text)
        .map_err(|error| PackError::new(format!("invalid XAIP program: {error}")))?;
    convert_fixture(fixture)
}

fn convert_fixture(fixture: FixtureProgram) -> Result<Program, PackError> {
    if fixture.schema != 1 {
        return Err(PackError::new(format!(
            "unsupported dev pack schema {} (expected 1)",
            fixture.schema
        )));
    }
    if fixture.pack_id.is_empty() {
        return Err(PackError::new("pack id must not be empty"));
    }

    let mut statuses = Vec::new();
    let mut status_map = BTreeMap::new();
    let mut seen_statuses = BTreeSet::new();
    for status in fixture.statuses {
        ensure_unique(&mut seen_statuses, &status.id, "status")?;
        let context = format!("status '{}'", status.id);
        let clock = parse_clock(status.clock.as_deref(), &context)?;
        let stack_policy = parse_stack_policy(status.stack_policy.as_deref(), &context)?;
        let id = StatusId(statuses.len());
        status_map.insert(status.id.clone(), id);
        statuses.push(StatusDef {
            attack_flat: status.attack_flat,
            attack_percent: status.attack_percent,
            id: status.id,
            name: status.name,
            tags: status.tags,
            max_stacks: status.max_stacks,
            stack_policy,
            duration_frames: status.duration_frames,
            clock,
        });
    }

    let mut operators = Vec::new();
    let mut seen_operators = BTreeSet::new();
    for operator in fixture.operators {
        ensure_unique(&mut seen_operators, &operator.id, "operator")?;
        let mut actions: Vec<Option<ActionDef>> = (0..ACTION_COUNT).map(|_| None).collect();
        let mut seen_actions = BTreeSet::new();
        for action in operator.actions {
            let code = ActionCode::from_code(&action.code).ok_or_else(|| {
                PackError::new(format!(
                    "operator '{}' has unknown action code '{}'",
                    operator.id, action.code
                ))
            })?;
            if !seen_actions.insert(code) {
                return Err(PackError::new(format!(
                    "operator '{}' defines action {} more than once",
                    operator.id, action.code
                )));
            }
            let context = format!("operator '{}' action {}", operator.id, action.code);
            if action.trigger.as_deref() != Some("enemy_stacks_reached")
                && (action.trigger_status.is_some() || action.trigger_stacks.is_some())
            {
                return Err(PackError::new(format!(
                    "{context} unexpected stack trigger fields"
                )));
            }
            let requirement = match (action.trigger.as_deref(), action.trigger_window_frames) {
                (None, None) => None,
                (None, _) => {
                    return Err(PackError::new(format!(
                        "{context} has trigger_window_frames without a trigger"
                    )));
                }
                (Some(trigger), None) => {
                    return Err(PackError::new(format!(
                        "{context} trigger {trigger} requires trigger_window_frames"
                    )));
                }
                (Some(trigger), Some(window_frames)) => Some(match trigger {
                    "main_final_strike" => ActionRequirement::MainFinalStrike { window_frames },
                    "ally_combo_hit" => ActionRequirement::AllyComboHit { window_frames },
                    "enemy_stacks_reached" => {
                        let (Some(id), Some(stacks)) =
                            (action.trigger_status, action.trigger_stacks)
                        else {
                            return Err(PackError::new(format!(
                                "{context} requires trigger_status and trigger_stacks"
                            )));
                        };
                        ActionRequirement::EnemyStacksReached {
                            status: resolve_status(&status_map, &id, &context)?,
                            stacks,
                            window_frames,
                        }
                    }
                    other => {
                        return Err(PackError::new(format!(
                            "{context} has unsupported trigger '{other}'"
                        )));
                    }
                }),
            };
            let clock = parse_clock(action.clock.as_deref(), &format!("{context} clock"))?;
            let cooldown_clock = parse_clock(
                action.cooldown_clock.as_deref(),
                &format!("{context} cooldown clock"),
            )?;
            if action.segments.is_empty() {
                return Err(PackError::new(format!(
                    "operator '{}' action {} has no segments",
                    operator.id, action.code
                )));
            }
            if code != ActionCode::M && action.segments.len() != 1 {
                return Err(PackError::new(format!(
                    "{context} must have exactly one segment in v1"
                )));
            }
            if action.cost_sp < 0 || action.cost_energy < 0.0 {
                return Err(PackError::new(format!("{context} has a negative cost")));
            }
            let mut segments = Vec::with_capacity(action.segments.len());
            for segment in action.segments {
                if segment.duration == 0 {
                    return Err(PackError::new(format!(
                        "{context} has a zero-duration segment"
                    )));
                }
                let mut hits = Vec::with_capacity(segment.hits.len());
                for hit in segment.hits {
                    if hit.at >= segment.duration {
                        return Err(PackError::new(format!(
                            "{context} has a hit at offset {} outside its segment of {} frames",
                            hit.at, segment.duration
                        )));
                    }
                    if hit.coeff < 0.0 || hit.poise < 0.0 {
                        return Err(PackError::new(format!(
                            "{context} has a negative damage coefficient or poise damage"
                        )));
                    }
                    if !(0.0..=1.0).contains(&hit.crit_rate) || hit.crit_damage < 0.0 {
                        return Err(PackError::new(format!(
                            "{context} has an invalid critical rate or multiplier"
                        )));
                    }
                    let crit =
                        (hit.crit_rate != 0.0 || hit.crit_damage != 0.0).then_some(CritSpec {
                            rate: hit.crit_rate,
                            damage: hit.crit_damage,
                        });
                    let mut applies = Vec::with_capacity(hit.statuses.len());
                    for apply in hit.statuses {
                        let status = resolve_status(&status_map, &apply.status, &context)?;
                        if apply.stacks == 0 {
                            return Err(PackError::new(format!(
                                "{context} applies status '{}' with zero stacks",
                                apply.status
                            )));
                        }
                        let target = match apply.target.as_deref().unwrap_or("enemy") {
                            "enemy" => EffectTarget::Enemy,
                            "self" => EffectTarget::SelfActor,
                            other => {
                                return Err(PackError::new(format!(
                                    "{context} has unknown status target '{other}'"
                                )));
                            }
                        };
                        applies.push(StatusApplyDef {
                            status,
                            stacks: apply.stacks,
                            target,
                        });
                    }
                    hits.push(HitDef {
                        at: hit.at,
                        coeff: hit.coeff,
                        poise: hit.poise,
                        sp_gain: hit.sp_gain,
                        energy_gain: hit.energy_gain,
                        team_energy_gain: hit.team_energy_gain,
                        crit,
                        consume_enemy: hit
                            .consume_enemy
                            .map(|id| resolve_status(&status_map, &id, &context))
                            .transpose()?,
                        statuses: applies,
                        final_strike: hit.final_strike,
                    });
                }
                segments.push(xaihi_lab::SegmentDef {
                    duration: segment.duration,
                    hits,
                });
            }
            actions[code.index()] = Some(ActionDef {
                code,
                note: action.note,
                requirement,
                clock,
                cooldown_clock,
                cooldown_frames: action.cooldown_frames,
                cost_sp: action.cost_sp,
                cost_energy: action.cost_energy,
                segments,
            });
        }
        operators.push(OperatorDef {
            id: operator.id,
            name: operator.name,
            rarity: operator.rarity,
            element: operator.element,
            profession: operator.profession,
            weapon_type: operator.weapon_type,
            attack: operator.attack,
            energy_max: operator.energy_max,
            actions,
        });
    }

    let mut gear = Vec::new();
    let mut gear_ids = BTreeSet::new();
    let mut seen_gear = BTreeSet::new();
    for item in fixture.gear {
        ensure_unique(&mut seen_gear, &item.id, "gear")?;
        gear_ids.insert(item.id.clone());
        let mut cooldown_deltas = Vec::with_capacity(item.cooldown_deltas.len());
        for delta in item.cooldown_deltas {
            let action = ActionCode::from_code(&delta.action).ok_or_else(|| {
                PackError::new(format!(
                    "gear '{}' has unknown action code '{}'",
                    item.id, delta.action
                ))
            })?;
            cooldown_deltas.push(CooldownDeltaDef {
                action,
                delta_frames: delta.delta_frames,
            });
        }
        let trigger = item
            .trigger
            .map(|t| {
                let context = format!("gear '{}' trigger", item.id);
                Ok::<_, PackError>(xaihi_lab::HitTrigger {
                    requires_status: t
                        .requires_status
                        .map(|id| resolve_status(&status_map, &id, &context))
                        .transpose()?,
                    energy_gain: t.energy_gain,
                    action: ActionCode::from_code(&t.action).ok_or_else(|| {
                        PackError::new(format!("{context}: unknown action {}", t.action))
                    })?,
                    ally: match t.source.as_str() {
                        "ally" => true,
                        "self" => false,
                        _ => {
                            return Err(PackError::new(format!(
                                "{context}: source must be ally or self"
                            )));
                        }
                    },
                    status: resolve_status(&status_map, &t.status, &context)?,
                    cooldown: t.cooldown,
                    once_per_cast: t.once_per_cast,
                })
            })
            .transpose()?;
        gear.push(GearDef {
            trigger,
            id: item.id,
            name: item.name,
            cooldown_deltas,
            attack_flat: item.attack_flat,
            attack_percent: item.attack_percent,
        });
    }

    let mut enemies = Vec::new();
    let mut seen_enemies = BTreeSet::new();
    for enemy in fixture.enemies {
        ensure_unique(&mut seen_enemies, &enemy.id, "enemy")?;
        if enemy.hp < 0.0 || enemy.poise < 0.0 {
            return Err(PackError::new(format!(
                "enemy '{}' has negative hp or poise",
                enemy.id
            )));
        }
        enemies.push(EnemyDef {
            id: enemy.id,
            name: enemy.name,
            hp: enemy.hp,
            poise: enemy.poise,
        });
    }

    let mut reactions = Vec::new();
    let mut seen_reactions = BTreeSet::new();
    for reaction in fixture.reactions {
        ensure_unique(&mut seen_reactions, &reaction.id, "reaction")?;
        if reaction.trigger_tag.is_empty()
            || reaction.threshold == 0
            || reaction.consume == 0
            || reaction.result_stacks == 0
        {
            return Err(PackError::new(format!(
                "reaction '{}' has invalid parameters",
                reaction.id
            )));
        }
        let result_status = resolve_status(
            &status_map,
            &reaction.result_status,
            &format!("reaction '{}'", reaction.id),
        )?;
        reactions.push(ReactionDef {
            id: reaction.id,
            trigger_tag: reaction.trigger_tag,
            threshold: reaction.threshold,
            consume: reaction.consume,
            result_status,
            result_stacks: reaction.result_stacks,
        });
    }

    let mut sets = Vec::new();
    let mut seen_sets = BTreeSet::new();
    for set in fixture.sets {
        ensure_unique(&mut seen_sets, &set.id, "set")?;
        for member in &set.members {
            if !gear_ids.contains(member) {
                return Err(PackError::new(format!(
                    "set '{}' references unknown gear '{}'",
                    set.id, member
                )));
            }
        }
        sets.push(SetDef {
            id: set.id,
            name: set.name,
            effect_summary: set.effect_summary,
            members: set.members,
        });
    }

    let program = Program {
        timeline: fixture
            .timeline
            .into_iter()
            .map(|i| xaihi_lab::timeline::Interval {
                start: i.start,
                end: i.end,
                lock_inputs: i.lock_inputs,
                cooldown_percent: i.cooldown_percent,
                window_percent: i.window_percent,
            })
            .collect(),
        pack_id: fixture.pack_id,
        fps: fixture.fps,
        operators,
        statuses,
        reactions,
        gear,
        enemies,
        sets,
        team_sp_max: fixture.team_sp_max,
        team_sp_regen: fixture.team_sp_regen.map(|regen| SpRegen {
            amount: regen.amount,
            every_frames: regen.every_frames,
        }),
        provenance: fixture.provenance,
    };
    program.validate_structure().map_err(PackError::new)?;
    Ok(program)
}

fn ensure_unique(seen: &mut BTreeSet<String>, id: &str, kind: &str) -> Result<(), PackError> {
    if id.is_empty() {
        return Err(PackError::new(format!("{kind} id must not be empty")));
    }
    if !seen.insert(id.to_string()) {
        return Err(PackError::new(format!("duplicate {kind} id '{id}'")));
    }
    Ok(())
}

fn resolve_status(
    map: &BTreeMap<String, StatusId>,
    id: &str,
    context: &str,
) -> Result<StatusId, PackError> {
    map.get(id)
        .copied()
        .ok_or_else(|| PackError::new(format!("{context} references unknown status '{id}'")))
}

fn parse_clock(value: Option<&str>, context: &str) -> Result<ClockDomain, PackError> {
    match value.unwrap_or("timeline") {
        "timeline" => Ok(ClockDomain::Timeline),
        "global_scaled" | "actor_local" | "action_local" | "projectile_local" => {
            Err(PackError::new(format!(
                "{context}: clock domain '{}' is not supported in v1 (only timeline)",
                value.unwrap_or_default()
            )))
        }
        other => Err(PackError::new(format!(
            "{context}: unknown clock domain '{other}'"
        ))),
    }
}

fn parse_stack_policy(value: Option<&str>, context: &str) -> Result<StackPolicy, PackError> {
    match value.unwrap_or("refresh") {
        "refresh" => Ok(StackPolicy::Refresh),
        "stack" => Ok(StackPolicy::Stack),
        other => Err(PackError::new(format!(
            "{context}: unknown stack policy '{other}'"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL_PACK: &str = r#"
schema = 1
pack_id = "minimal"
fps = 30

[[operators]]
id = "alpha"
name = "Alpha"
attack = 100.0

[[operators.actions]]
code = "C"
segments = [{ duration = 1 }]

[[enemies]]
id = "dummy"
name = "Dummy"
hp = 10.0
poise = 10.0
"#;

    #[test]
    fn reject_invalid_imports() {
        for extra in [
            "[[timeline]]\nstart=4\nend=4",
            "[[timeline]]\nstart=1\nend=4\n[[timeline]]\nstart=3\nend=5",
            "[[operators]]\nid='alpha'\nname='Again'\nattack=1.0",
            "[[reactions]]\nid='test'\ntrigger_tag='tag'\nthreshold=1\nconsume=1\nresult_status='absent'",
        ] {
            assert!(
                parse_toml_program(&format!("{MINIMAL_PACK}\n{extra}")).is_err(),
                "{extra}"
            );
        }
        for invalid in [
            "duration=0",
            "duration=1, hits=[{at=1,coeff=1.0}]",
            "duration=1, unknown_effect=true",
        ] {
            assert!(parse_toml_program(&MINIMAL_PACK.replace("duration = 1", invalid)).is_err());
        }
    }
    #[test]
    fn minimal_fixture_parses() {
        let program = parse_toml_program(MINIMAL_PACK).expect("minimal fixture should parse");
        assert_eq!(program.pack_id, "minimal");
        assert_eq!(program.operators.len(), 1);
        assert_eq!(program.enemies.len(), 1);
    }

    #[test]
    fn unsupported_clock_domain_is_reported() {
        let text = MINIMAL_PACK.replace(
            "segments = [{ duration = 1 }]",
            "clock = \"action_local\"\nsegments = [{ duration = 1 }]",
        );
        let error = parse_toml_program(&text).expect_err("non-timeline clocks are unsupported");
        assert!(
            error.message.contains("not supported in v1"),
            "{}",
            error.message
        );
    }

    #[test]
    fn unknown_fixture_fields_are_rejected() {
        let text = MINIMAL_PACK.replace("fps = 30", "fps = 30\nextra = true");
        let error = parse_toml_program(&text).expect_err("unknown fields must fail");
        assert!(error.message.contains("extra"), "{}", error.message);
    }

    #[test]
    fn operator_metadata_and_ally_combo_trigger_parse() {
        let text = r#"
schema = 1
pack_id = "meta"
fps = 30

[[operators]]
id = "alpha"
name = "Alpha"
rarity = 5
element = "electric"
profession = "caster"
weapon_type = "staff"
attack = 100.0
energy_max = 80.0

[[operators.actions]]
code = "M"
segments = [{ duration = 1 }]

[[operators.actions]]
code = "E"
trigger = "ally_combo_hit"
trigger_window_frames = 150
segments = [{ duration = 1 }]

[[gear]]
id = "g_attack"
name = "Attack Gear"
attack_flat = 10.0
attack_percent = 0.1

[[enemies]]
id = "dummy"
name = "Dummy"
hp = 10.0
poise = 10.0
"#;
        let program = parse_toml_program(text).expect("metadata/trigger fixture should parse");
        let operator = &program.operators[0];
        assert_eq!(operator.rarity, Some(5));
        assert_eq!(operator.element.as_deref(), Some("electric"));
        assert_eq!(operator.profession.as_deref(), Some("caster"));
        assert_eq!(operator.weapon_type.as_deref(), Some("staff"));
        assert_eq!(operator.energy_max, Some(80.0));
        assert_eq!(
            operator.action(ActionCode::E).and_then(|a| a.requirement),
            Some(ActionRequirement::AllyComboHit { window_frames: 150 })
        );
        assert_eq!(program.gear.len(), 1);
        assert_eq!(program.gear[0].attack_flat, 10.0);
        assert_eq!(program.gear[0].attack_percent, 0.1);
    }
}

#[test]
fn hit_trigger_invalid_definitions_are_not_ignored() {
    let source = include_str!("../../../fixtures/packs/effect-lab.toml");
    for (from, to) in [
        ("source=\"ally\"", "source=\"unknown\""),
        ("action=\"E\"", "action=\"bad\""),
        ("status=\"long\"", "status=\"absent\""),
        ("energy_gain=5.0", "energy_gain=-1.0"),
        ("attack_percent = 0.2", "attack_percent = nan"),
        ("cooldown=60", "bad_option=60"),
    ] {
        assert!(
            parse_toml_program(&source.replace(from, to)).is_err(),
            "{to}"
        );
    }
}
