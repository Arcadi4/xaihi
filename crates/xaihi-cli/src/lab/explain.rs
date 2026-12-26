use xaihi_lab::{
    CommandCode, CommandId, CommandResult, EventKind, Frame, Program, ResourceReason,
    ResourceScope, SimEvent, SimResult, StatusChangeKind,
};

use crate::lab::common::{
    command_id_label, command_with_trigger, fmt_number, outcome_label, status_id_label,
    status_target_label,
};

pub fn render_frame_explain(
    result: &SimResult,
    program: &Program,
    frame: Frame,
) -> Result<String, String> {
    if frame >= result.end_frame {
        return Err(format!(
            "frame {} is outside simulated frames 0..{}",
            frame, result.end_frame
        ));
    }
    let mut out = String::new();
    out.push_str(&format!("frame {frame}\n"));
    let events: Vec<&SimEvent> = result
        .events
        .iter()
        .filter(|event| event.frame == frame)
        .collect();
    if events.is_empty() {
        out.push_str("events: none\n");
        return Ok(out);
    }
    out.push_str("events:\n");
    for event in events {
        out.push_str(&format!(
            "  [s{:04}][{}] {}\n",
            event.seq,
            event.phase.as_str(),
            event_text(event, result, program)
        ));
    }
    Ok(out)
}

pub fn render_command_explain(
    result: &SimResult,
    program: &Program,
    command_id: &str,
) -> Result<String, String> {
    let Some((index, command)) = result
        .commands
        .iter()
        .enumerate()
        .find(|(_, command)| command.id == command_id)
    else {
        return Err(format!("unknown command id '{command_id}'"));
    };
    let mut out = String::new();
    out.push_str(&format!(
        "command {}: {}\n",
        command.id,
        command_with_trigger(command)
    ));
    out.push_str(&format!(
        "declaration: {}/{}\n",
        index + 1,
        result.commands.len()
    ));
    out.push_str(&format!(
        "queue-position: {}\n",
        queue_position(result, index, command)
    ));
    out.push_str(&format!(
        "outcome: {}\n",
        outcome_label(result, &command.outcome)
    ));
    out.push_str(&crate::lab::analyze::diagnostics::waits(result, index));
    let events: Vec<&SimEvent> = result
        .events
        .iter()
        .filter(|event| event_command_id(event) == Some(CommandId(index)))
        .collect();
    if events.is_empty() {
        out.push_str("events: none\n");
        return Ok(out);
    }
    out.push_str("events:\n");
    for event in events {
        out.push_str(&format!(
            "  f{} [s{:04}][{}] {}\n",
            event.frame,
            event.seq,
            event.phase.as_str(),
            event_text(event, result, program)
        ));
    }
    Ok(out)
}

fn queue_position(result: &SimResult, index: usize, command: &CommandResult) -> String {
    let same_queue = |other: &CommandResult| match command.code {
        CommandCode::Action(_) => {
            matches!(other.code, CommandCode::Action(_)) && other.slot == command.slot
        }
        CommandCode::Switch => matches!(other.code, CommandCode::Switch),
    };
    let total = result
        .commands
        .iter()
        .filter(|other| same_queue(other))
        .count();
    let position = result
        .commands
        .iter()
        .take(index + 1)
        .filter(|other| same_queue(other))
        .count();
    match command.code {
        CommandCode::Action(_) => format!(
            "slot {} queue {position}/{total}",
            command
                .slot
                .map(|slot| slot.to_string())
                .unwrap_or_default()
        ),
        CommandCode::Switch => format!("team switch queue {position}/{total}"),
    }
}

fn event_command_id(event: &SimEvent) -> Option<CommandId> {
    match &event.kind {
        EventKind::CommandAccepted { command, .. }
        | EventKind::CommandRejected { command, .. }
        | EventKind::MainChanged { command, .. }
        | EventKind::ActionStarted { command, .. }
        | EventKind::SegmentStarted { command, .. }
        | EventKind::ActionEnded { command, .. }
        | EventKind::Hit { command, .. }
        | EventKind::CooldownStarted { command, .. }
        | EventKind::CooldownReady { command, .. } => Some(*command),
        EventKind::ResourceChanged { source_command, .. }
        | EventKind::StatusChanged { source_command, .. }
        | EventKind::ReactionTriggered { source_command, .. }
        | EventKind::EnemyBroken { source_command } => *source_command,
        EventKind::ComboWindowOpened { source_command, .. } => Some(*source_command),
    }
}

fn source_suffix(result: &SimResult, command: Option<CommandId>) -> String {
    command
        .map(|command| format!(" ({})", command_id_label(result, command)))
        .unwrap_or_default()
}

fn event_text(event: &SimEvent, result: &SimResult, program: &Program) -> String {
    match &event.kind {
        EventKind::CommandAccepted { command, .. } => {
            let id = command_id_label(result, *command);
            let label = result
                .commands
                .get(command.0)
                .map(command_with_trigger)
                .unwrap_or_default();
            format!("command {id} accepted: {label}")
        }
        EventKind::CommandRejected {
            command, reason, ..
        } => {
            let id = command_id_label(result, *command);
            let label = result
                .commands
                .get(command.0)
                .map(command_with_trigger)
                .unwrap_or_default();
            format!(
                "command {id} rejected: {label} reason={}",
                crate::lab::common::block_reason_label(reason)
            )
        }
        EventKind::MainChanged { from, to, command } => format!(
            "main {from} -> {to} ({})",
            command_id_label(result, *command)
        ),
        EventKind::ActionStarted {
            command,
            slot,
            action,
            segment,
            action_end,
            segment_end,
        } => format!(
            "action started: {} {action} {slot} segment={} action-end={action_end} segment-end={segment_end}",
            command_id_label(result, *command),
            segment + 1
        ),
        EventKind::SegmentStarted {
            command,
            slot,
            action,
            segment,
            segment_end,
        } => format!(
            "action segment: {} {action} {slot} segment={} segment-end={segment_end}",
            command_id_label(result, *command),
            segment + 1
        ),
        EventKind::ActionEnded {
            command,
            slot,
            action,
        } => format!(
            "action ended: {} {action} {slot}",
            command_id_label(result, *command)
        ),
        EventKind::Hit {
            command,
            slot,
            action,
            segment,
            damage,
            poise_damage,
            crit,
            hp_after,
            poise_after,
            ..
        } => {
            let crit = match crit {
                Some(true) => " crit=yes",
                Some(false) => " crit=no",
                None => "",
            };
            format!(
                "hit: {} {action} {slot} -> {} segment={} damage={} poise-dmg={} hp={} poise-after={}{crit}",
                command_id_label(result, *command),
                result.enemy_label,
                segment + 1,
                fmt_number(*damage),
                fmt_number(*poise_damage),
                fmt_number(*hp_after),
                fmt_number(*poise_after),
            )
        }
        EventKind::ResourceChanged {
            scope,
            before,
            after,
            reason,
            source_command,
        } => {
            let scope = match scope {
                ResourceScope::TeamSp => "sp".to_string(),
                ResourceScope::ActorEnergy(slot) => format!("{slot}.energy"),
            };
            let reason = match reason {
                ResourceReason::ActionCost(action) => format!("cost({action})"),
                ResourceReason::HitGain(action) => format!("gain({action})"),
                ResourceReason::SpRegen => "sp-regen".to_string(),
            };
            format!(
                "resource: {scope} {} -> {} {reason}{}",
                fmt_number(*before),
                fmt_number(*after),
                source_suffix(result, *source_command)
            )
        }
        EventKind::CooldownStarted {
            slot,
            action,
            base_frames,
            delta_frames,
            ready_frame,
            command,
        } => format!(
            "cooldown started: {slot} {action} base={base_frames} delta={delta_frames:+} ready={ready_frame} ({})",
            command_id_label(result, *command)
        ),
        EventKind::CooldownReady {
            slot,
            action,
            command,
        } => format!(
            "cooldown ready: {slot} {action} ({})",
            command_id_label(result, *command)
        ),
        EventKind::ComboWindowOpened {
            slot,
            action,
            until,
            source_command,
        } => format!(
            "combo window: {slot} {action} until={until}{}",
            source_suffix(result, Some(*source_command))
        ),
        EventKind::StatusChanged {
            source_gear: _,
            target,
            status,
            kind,
            stacks_before,
            stacks_after,
            expires_at,
            source_command,
        } => {
            let expires = expires_at
                .map(|frame| frame.to_string())
                .unwrap_or_else(|| "none".to_string());
            format!(
                "status: {} {} {} {stacks_before}->{stacks_after} expires={expires}{}",
                status_target_label(result, *target),
                status_id_label(program, *status),
                status_change_label(*kind),
                source_suffix(result, *source_command)
            )
        }
        EventKind::ReactionTriggered {
            target,
            reaction,
            tag,
            consumed,
            result_status,
            result_stacks,
            source_command,
        } => {
            let reaction_id = program
                .reactions
                .get(reaction.0)
                .map(|def| def.id.clone())
                .unwrap_or_else(|| format!("R{}", reaction.0));
            format!(
                "reaction: {} {reaction_id} consumed={consumed} tag={tag} -> {} x{result_stacks}{}",
                status_target_label(result, *target),
                status_id_label(program, *result_status),
                source_suffix(result, *source_command)
            )
        }
        EventKind::EnemyBroken { source_command } => format!(
            "enemy broken: {}{}",
            result.enemy_label,
            source_suffix(result, *source_command)
        ),
    }
}

fn status_change_label(kind: StatusChangeKind) -> &'static str {
    match kind {
        StatusChangeKind::Applied => "applied",
        StatusChangeKind::Refreshed => "refreshed",
        StatusChangeKind::Stacked => "stacked",
        StatusChangeKind::Consumed => "consumed",
        StatusChangeKind::Expired => "expired",
    }
}
