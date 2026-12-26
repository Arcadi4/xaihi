use super::{Metrics, collect, resources::Balance};
use crate::lab::common::{block_reason_label, command_with_trigger, fmt_number};
use std::path::Path;
use xaihi_lab::{CommandOutcome, SimInput, SimResult, SlotId};

pub fn render_analysis(
    axis_path: &Path,
    input: &SimInput<'_>,
    result: &SimResult,
    compact: bool,
) -> String {
    let program = input.program;
    let Metrics {
        windows,
        edges,
        busy,
        started,
        resources,
        ..
    } = collect(input, result);
    let mut out = String::new();
    out.push_str("xaihi rotation analysis\n");
    out.push_str(&format!("pack: {}\n", program.pack_id));
    out.push_str(&format!(
        "axis: {}\n",
        axis_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("<axis>")
    ));
    out.push_str(&format!("fps: {}\n", program.fps));
    out.push_str(&format!("frames: 0..{}\n", result.end_frame));
    out.push_str("mode: expected (scheduling metrics do not depend on damage RNG)\n");

    let mut issues: Vec<String> = Vec::new();
    let (mut accepted, mut rejected, mut never_ready, mut not_reached) = (0u32, 0u32, 0u32, 0u32);

    for command in &result.commands {
        match &command.outcome {
            CommandOutcome::Accepted { .. } => accepted += 1,
            CommandOutcome::Rejected { frame, reason } => {
                rejected += 1;
                let line = format!(
                    "{} {}: rejected at frame {frame} ({})",
                    command.id,
                    command_with_trigger(command),
                    block_reason_label(reason)
                );
                issues.push(line);
            }
            CommandOutcome::NeverReady { last_reason } => {
                never_ready += 1;
                let reason = last_reason
                    .as_ref()
                    .map(block_reason_label)
                    .unwrap_or_else(|| "none".to_string());
                let line = format!(
                    "{} {}: never-ready (last reason {reason})",
                    command.id,
                    command_with_trigger(command)
                );
                issues.push(line);
            }
            CommandOutcome::NotReached { reason } => {
                not_reached += 1;
                let line = format!(
                    "{} {}: not reached ({reason:?})",
                    command.id,
                    command_with_trigger(command)
                );
                issues.push(line);
            }
        }
    }
    out.push_str("commands:\n");
    out.push_str(&format!(
        "  accepted={accepted} rejected={rejected} never-ready={never_ready} not-reached={not_reached}\n"
    ));
    if !compact {
        for line in &issues {
            out.push_str(&format!("  {line}\n"));
        }
    }
    out.push_str("combo-windows:\n");
    if windows.is_empty() {
        out.push_str("  none\n");
    } else {
        for ((slot, action), (requirement, window_stats)) in &windows {
            let (trigger, window_frames) =
                crate::lab::action_facts::requirement_facts(program, *requirement);
            let average = if window_stats.consumed == 0 {
                "-".to_string()
            } else {
                format!(
                    "{} frames",
                    fmt_number(
                        window_stats.consume_delay_sum as f64 / f64::from(window_stats.consumed)
                    )
                )
            };
            out.push_str(&format!(
                "  {slot} {action} requires={trigger} window={window_frames}: opened={} refreshed={} consumed={} expired={} still-open={} avg-consume-delay={average}\n",
                window_stats.opened,
                window_stats.refreshed,
                window_stats.consumed,
                window_stats.expired,
                u32::from(window_stats.active.is_some())
            ));
            if window_stats.active.is_some() {
                issues.push(format!(
                    "{slot} {action}: simulation ended with open window"
                ));
            }
            if window_stats.expired > 0 {
                let requests = result
                    .commands
                    .iter()
                    .filter(|c| {
                        c.slot == Some(*slot) && c.code == xaihi_lab::CommandCode::Action(*action)
                    })
                    .count();
                if requests == window_stats.consumed as usize {
                    issues.push(format!(
                        "{slot} {action}: no unfulfilled request (requests={requests})"
                    ));
                }
                issues.push(format!(
                    "{slot} {action}: {} trigger window(s) expired unused (opened={}, consumed={})",
                    window_stats.expired, window_stats.opened, window_stats.consumed
                ));
            }
        }
    }

    out.push_str("trigger-chains:\n");
    if edges.is_empty() {
        out.push_str("  none\n");
    } else {
        for ((source, slot, action), edge) in &edges {
            out.push_str(&format!(
                "  {source} -> {slot} {action}: opened={} used={} expired={}\n",
                edge.opened, edge.used, edge.expired
            ));
        }
    }

    out.push_str("resources:\n");
    render_balance(&mut out, "sp", &resources.sp);
    for (i, slot) in input.slots.iter().enumerate() {
        if slot.operator.is_some() {
            render_balance(
                &mut out,
                &format!("{}.energy", SlotId(i as u8)),
                &resources.energy[i],
            );
        }
    }

    out.push_str("actions:\n");
    for (index, slot_config) in input.slots.iter().enumerate() {
        let Some(operator_id) = slot_config.operator else {
            continue;
        };
        let slot = SlotId(index as u8);
        let operator_name = program
            .operator(operator_id)
            .map(|operator| operator.id.as_str())
            .unwrap_or("?");
        let idle = result.end_frame.0.saturating_sub(busy[index] as u32);
        out.push_str(&format!(
            "  {slot} {operator_name}: started={} busy={} idle={idle}\n",
            started[index], busy[index]
        ));
    }
    if input
        .slots
        .iter()
        .all(|slot_config| slot_config.operator.is_none())
    {
        out.push_str("  none\n");
    }

    issues.extend(super::diagnostics::issues(input, result));
    out.push_str("issues:\n");
    if issues.is_empty() {
        out.push_str("  none\n");
    } else {
        for issue in &issues {
            out.push_str(&format!("  - {issue}\n"));
        }
    }
    if compact {
        return out;
    }
    out.push_str("notes:\n");
    out.push_str("  - opened counts every combo-window opening event; refreshed counts openings while the same action already had an active window\n");
    out.push_str("  - consumed counts requirement actions that started inside a window; expired counts windows that reached their exclusive until frame unused\n");
    out.push_str("  - avg-consume-delay uses the most recent opening/refresh; trigger-chains attribute a window to the source command's action and slot\n");
    out.push_str("  - busy sums action_started durations clamped to the simulated end; idle is end minus busy per slot\n");
    out.push_str("  - this is a metric report, not a scalar difficulty or DPS score\n");
    out
}

fn render_balance(out: &mut String, label: &str, b: &Balance) {
    out.push_str(&format!(
        "  {label}: start={} end={} min={} max={} gained={} spent={}\n",
        fmt_number(b.start),
        fmt_number(b.end),
        fmt_number(b.min),
        fmt_number(b.max),
        fmt_number(b.gained),
        fmt_number(b.spent)
    ));
}
