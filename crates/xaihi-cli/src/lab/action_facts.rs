use xaihi_lab::{ActionDef, ActionRequirement, EffectTarget, EffectiveCooldown, Program};

use crate::lab::common::{fmt_number, status_id_label};

/// Renders one action's static facts for `data show operator` and `inspect`.
/// Hit offsets are zero-based frames relative to the action start, computed
/// across the action's segments in declaration order.
pub(crate) fn action_fact_lines(
    program: &Program,
    action: &ActionDef,
    cooldown: EffectiveCooldown,
    indent: &str,
) -> Vec<String> {
    let child_indent = format!("{indent}  ");
    let mut lines = Vec::new();
    lines.push(format!(
        "{indent}{} {} cost-sp={} cost-energy={} cooldown={}{:+}={} duration={} segments={}",
        action.code.as_str(),
        if action.code.is_main_only() {
            "main-only"
        } else {
            "all"
        },
        action.cost_sp,
        fmt_number(action.cost_energy),
        cooldown.base_frames,
        cooldown.delta_frames,
        cooldown.effective_frames,
        action.total_duration(),
        action.segments.len()
    ));
    if let Some(note) = &action.note {
        lines.push(format!("{child_indent}note: {note}"));
    }
    if let Some(requirement) = action.requirement {
        let (trigger, window_frames) = requirement_facts(program, requirement);
        lines.push(format!(
            "{child_indent}requires: {trigger} window={window_frames} frames"
        ));
    }

    let mut elapsed = 0u32;
    let mut hit_count = 0usize;
    for segment in &action.segments {
        for hit in &segment.hits {
            hit_count += 1;
            let offset = elapsed + hit.at;
            let mut line = format!(
                "{child_indent}hit +{offset} coeff={} poise={} sp-gain={} energy-gain={}",
                fmt_number(hit.coeff),
                fmt_number(hit.poise),
                hit.sp_gain,
                fmt_number(hit.energy_gain)
            );
            if hit.team_energy_gain != 0.0 {
                line.push_str(&format!(
                    " team-energy-gain={}",
                    fmt_number(hit.team_energy_gain)
                ));
            }
            if let Some(crit) = &hit.crit {
                line.push_str(&format!(
                    " crit={}/{}",
                    fmt_number(crit.rate),
                    fmt_number(crit.damage)
                ));
            }
            let statuses = if hit.statuses.is_empty() {
                "none".to_string()
            } else {
                hit.statuses
                    .iter()
                    .map(|apply| {
                        let target = match apply.target {
                            EffectTarget::Enemy => "enemy",
                            EffectTarget::SelfActor => "self",
                        };
                        format!(
                            "{} x{} {target}",
                            status_id_label(program, apply.status),
                            apply.stacks
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            line.push_str(&format!(" statuses={statuses}"));
            if let Some(id) = hit.consume_enemy {
                line.push_str(&format!(" consume-enemy={}", status_id_label(program, id)));
            }
            lines.push(line);
        }
        elapsed = elapsed.saturating_add(segment.duration);
    }
    if hit_count == 0 {
        lines.push(format!("{child_indent}hits: none"));
    }
    lines
}

pub(crate) fn requirement_facts(
    program: &Program,
    requirement: ActionRequirement,
) -> (String, u32) {
    match requirement {
        ActionRequirement::MainFinalStrike { window_frames } => {
            ("main-final-strike".into(), window_frames)
        }
        ActionRequirement::AllyComboHit { window_frames } => {
            ("ally-combo-hit".into(), window_frames)
        }
        ActionRequirement::EnemyStacksReached {
            status,
            stacks,
            window_frames,
        } => (
            format!(
                "enemy-stacks-reached({}>={stacks})",
                status_id_label(program, status)
            ),
            window_frames,
        ),
    }
}
