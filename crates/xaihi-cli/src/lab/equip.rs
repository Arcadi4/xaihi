use std::path::Path;

use xaihi_lab::{ActionCode, GearId, Program, SLOT_COUNT, SlotId};

use crate::lab::common::fmt_number;
use crate::lab::xai::ResolvedAxis;

#[derive(Clone, Debug)]
pub struct GearOverride {
    pub slot: SlotId,
    pub gears: Vec<GearId>,
}

pub fn parse_overrides(
    inputs: &[String],
    program: &Program,
    resolved: &ResolvedAxis,
) -> Result<Vec<GearOverride>, String> {
    let mut overrides = Vec::new();
    for input in inputs {
        let Some((slot_text, gears_text)) = input.split_once('=') else {
            return Err(format!("--slot '{input}' must use SLOT=GEAR[,GEAR...]"));
        };
        let slot_text = slot_text.trim();
        let mut chars = slot_text.chars();
        let slot = match (chars.next(), chars.next()) {
            (Some(letter), None) => SlotId::from_letter(letter).ok_or_else(|| {
                format!("invalid slot '{slot_text}' in --slot '{input}' (expected A-D)")
            })?,
            _ => {
                return Err(format!(
                    "invalid slot '{slot_text}' in --slot '{input}' (expected A-D)"
                ));
            }
        };
        let index = slot.index().expect("validated slot letter");
        if resolved.slots[index].operator.is_none() {
            return Err(format!("slot {slot} is empty in this axis"));
        }
        if overrides
            .iter()
            .any(|entry: &GearOverride| entry.slot == slot)
        {
            return Err(format!("slot {slot} is overridden more than once"));
        }
        let gears = if gears_text.trim().is_empty() {
            Vec::new()
        } else {
            let mut gears = Vec::new();
            for part in gears_text.split(',') {
                let id = part.trim();
                if id.is_empty() {
                    return Err(format!("empty gear id in --slot '{input}'"));
                }
                let Some(gear) = program.gear_index(id) else {
                    return Err(format!("unknown gear '{id}' in --slot '{input}'"));
                };
                if gears.contains(&gear) {
                    return Err(format!(
                        "gear '{id}' appears more than once in --slot '{input}'"
                    ));
                }
                gears.push(gear);
            }
            gears
        };
        overrides.push(GearOverride { slot, gears });
    }
    overrides.sort_by_key(|entry| entry.slot);
    Ok(overrides)
}

pub fn apply_overrides(resolved: &ResolvedAxis, overrides: &[GearOverride]) -> ResolvedAxis {
    let mut after = resolved.clone();
    for entry in overrides {
        after.slots[entry.slot.index().expect("validated slot")].gears = entry.gears.clone();
    }
    after
}

pub fn render_preview(
    program: &Program,
    axis_path: &Path,
    before: &ResolvedAxis,
    after: &ResolvedAxis,
    overrides: &[GearOverride],
) -> String {
    let mut out = String::new();
    out.push_str("xaihi equip preview\n");
    out.push_str(&format!("pack: {}\n", program.pack_id));
    out.push_str(&format!(
        "axis: {}\n",
        axis_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("<axis>")
    ));
    out.push_str(&format!("fps: {}\n", program.fps));
    out.push_str("mode: static (no simulation)\n");
    out.push_str("changes:\n");
    if overrides.is_empty() {
        out.push_str("  none\n");
    } else {
        for entry in overrides {
            let index = entry.slot.index().expect("validated slot");
            out.push_str(&format!(
                "  {}: {} -> {}\n",
                entry.slot,
                gear_list(program, &before.slots[index].gears),
                gear_list(program, &after.slots[index].gears)
            ));
        }
    }

    out.push_str("slots:\n");
    for index in 0..SLOT_COUNT {
        let slot = SlotId(index as u8);
        let Some(operator_id) = after.slots[index].operator else {
            continue;
        };
        let Some(operator) = program.operator(operator_id) else {
            continue;
        };
        let before_attack = program
            .effective_attack(operator_id, &before.slots[index].gears)
            .unwrap_or(operator.attack);
        let after_attack = program
            .effective_attack(operator_id, &after.slots[index].gears)
            .unwrap_or(operator.attack);
        let attack_note = if (after_attack - before_attack).abs() > f64::EPSILON {
            let delta = after_attack - before_attack;
            format!(
                " (was {}, delta {})",
                fmt_number(before_attack),
                if delta > 0.0 {
                    format!("+{}", fmt_number(delta))
                } else {
                    fmt_number(delta)
                }
            )
        } else {
            String::new()
        };
        out.push_str(&format!(
            "  {slot} {} ({}) attack={}{attack_note} gears={}:\n",
            operator.id,
            operator.name,
            fmt_number(after_attack),
            gear_list(program, &after.slots[index].gears)
        ));
        for code in ActionCode::ALL {
            let Some(action) = operator.action(code) else {
                continue;
            };
            let Some(after_cd) =
                program.effective_cooldown(operator_id, &after.slots[index].gears, code)
            else {
                continue;
            };
            let before_cd =
                program.effective_cooldown(operator_id, &before.slots[index].gears, code);
            let comparison = match before_cd {
                Some(before_cd) if before_cd != after_cd => format!(
                    " (was {}{:+}={}; effective delta {:+} frames)",
                    before_cd.base_frames,
                    before_cd.delta_frames,
                    before_cd.effective_frames,
                    i64::from(after_cd.effective_frames) - i64::from(before_cd.effective_frames)
                ),
                _ => String::new(),
            };
            out.push_str(&format!(
                "    {code} {} cost-sp={} cost-energy={} cooldown={}{:+}={}{comparison}\n",
                if code.is_main_only() {
                    "main-only"
                } else {
                    "all"
                },
                action.cost_sp,
                fmt_number(action.cost_energy),
                after_cd.base_frames,
                after_cd.delta_frames,
                after_cd.effective_frames,
            ));
        }
    }
    out.push_str("notes:\n");
    out.push_str("  - static preview; no simulation is run\n");
    out.push_str("  - attack aggregation from gear.attack_flat/attack_percent and gear cooldown deltas are modelled; other stats, set effects, costs, energy, and trigger conditions are not recalculated\n");
    out
}

fn gear_list(program: &Program, gears: &[GearId]) -> String {
    if gears.is_empty() {
        return "-".to_string();
    }
    gears
        .iter()
        .map(|gear_id| {
            program
                .gear(*gear_id)
                .map(|gear| gear.id.clone())
                .unwrap_or_else(|| format!("?{}", gear_id.0))
        })
        .collect::<Vec<_>>()
        .join(",")
}
