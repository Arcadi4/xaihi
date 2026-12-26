use std::path::Path;

use xaihi_lab::{ActionCode, Program, SlotId};

use crate::lab::action_facts::action_fact_lines;
use crate::lab::common::fmt_number;
use crate::lab::xai::ResolvedAxis;

pub(crate) fn render_inspect(
    program: &Program,
    axis_path: &Path,
    resolved: &ResolvedAxis,
) -> String {
    let mut out = String::new();
    out.push_str("xaihi inspect\n");
    out.push_str(&format!("pack: {}\n", program.pack_id));
    if let Some(axis_name) = axis_path.file_name().and_then(|name| name.to_str()) {
        out.push_str(&format!("axis: {axis_name}\n"));
    }
    out.push_str(&format!("frames: 0..{}\n", resolved.end_frame));
    out.push_str(&format!("initial-main: {}\n", resolved.main));
    out.push_str(&format!("initial-sp: {}\n", resolved.initial_sp));
    if let Some(max) = program.team_sp_max {
        out.push_str(&format!("sp-max: {max}\n"));
    }
    if let Some(regen) = program.team_sp_regen {
        out.push_str(&format!(
            "sp-regen: {} per {} frames\n",
            regen.amount, regen.every_frames
        ));
    }
    if let Some(enemy) = program.enemy(resolved.enemy) {
        out.push_str(&format!(
            "enemy: {} {} ({}) hp={} poise={}\n",
            resolved.enemy_label,
            enemy.id,
            enemy.name,
            fmt_number(enemy.hp),
            fmt_number(enemy.poise)
        ));
    }

    out.push_str("slots:\n");
    for (index, slot) in resolved.slots.iter().enumerate() {
        let Some(operator_id) = slot.operator else {
            continue;
        };
        let slot_id = SlotId(index as u8);
        let Some(operator) = program.operator(operator_id) else {
            continue;
        };
        let gears = if slot.gears.is_empty() {
            "-".to_string()
        } else {
            slot.gears
                .iter()
                .map(|gear_id| {
                    program
                        .gear(*gear_id)
                        .map(|gear| gear.id.clone())
                        .unwrap_or_else(|| format!("?{}", gear_id.0))
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        let energy_max = operator
            .energy_max
            .map(|max| format!(" energy-max={}", fmt_number(max)))
            .unwrap_or_default();
        out.push_str(&format!(
            "  {slot_id} {} ({}) initial-energy={}{energy_max} gears={gears}{}\n",
            operator.id,
            operator.name,
            slot.initial_energy,
            if slot_id == resolved.main {
                " [main]"
            } else {
                ""
            }
        ));
        for gear in &slot.gears {
            out.push_str(&crate::lab::analyze::effects::gear_rule(
                program,
                program.gear(*gear).unwrap(),
            ));
        }
        for code in ActionCode::ALL {
            let Some(action) = operator.action(code) else {
                continue;
            };
            let Some(cooldown) = program.effective_cooldown(operator_id, &slot.gears, code) else {
                continue;
            };
            for line in action_fact_lines(program, action, cooldown, "    ") {
                out.push_str(&line);
                out.push('\n');
            }
        }
    }

    if !program.provenance.is_empty() {
        out.push_str("provenance:\n");
        for line in &program.provenance {
            out.push_str(&format!("  - {line}\n"));
        }
    }
    out.push_str("limitations:\n");
    for limitation in [
        "action variants and conditional effects beyond combo windows and gear hit triggers: not modelled",
        "ultimate-gain efficiency/modifiers, special charge rules, and SP regeneration pauses/modifiers: not modelled",
        "cancel windows, dodge offsets, and input buffering: not modelled",
        "enemy attachment/anomaly/reaction rules beyond pack-declared fixed rules: not modelled",
        "cooldown changes after action start: not modelled",
        "non-timeline clock domains: rejected at load",
        "non-main AI basic attacks and level/stat growth: not modelled",
        "equipment effects beyond attack_flat, attack_percent, cooldown deltas and gear hit triggers: not modelled",
    ] {
        out.push_str("  - ");
        out.push_str(limitation);
        out.push('\n');
    }
    out
}
