use std::collections::{BTreeMap, BTreeSet};

use xaihi_lab::{
    ActionCode, EventKind, Frame, FrameSnapshot, Program, ResourceReason, ResourceScope,
    SLOT_COUNT, SimResult, SlotId, StatusChangeKind, StatusId, StatusTarget,
};

use crate::lab::common::{
    command_id_label, command_with_trigger, fmt_number, outcome_label, random_label,
    status_id_label, status_target_label,
};

#[derive(Clone, Debug)]
struct EffectLane {
    order: u8,
    status: StatusId,
    label: String,
}

#[derive(Clone, Copy)]
struct LastStatusChange {
    kind: StatusChangeKind,
    before: u32,
    after: u32,
}

pub fn render_track(result: &SimResult, program: &Program, from: Frame, to: Frame) -> String {
    let mut lane_keys: BTreeSet<(u8, usize)> = BTreeSet::new();
    for event in &result.events {
        if let EventKind::StatusChanged { target, status, .. } = &event.kind {
            lane_keys.insert((target_order(*target), status.0));
        }
    }
    for snapshot in &result.snapshots {
        for (index, actor) in snapshot.actors.iter().enumerate() {
            for status in &actor.statuses {
                lane_keys.insert((index as u8, status.status.0));
            }
        }
        for status in &snapshot.enemy.statuses {
            lane_keys.insert((4, status.status.0));
        }
    }

    let lanes: Vec<EffectLane> = lane_keys
        .into_iter()
        .map(|(order, status_index)| {
            let status = StatusId(status_index);
            let status_label = status_id_label(program, status);
            let prefix = if order < SLOT_COUNT as u8 {
                SlotId(order).to_string()
            } else {
                result.enemy_label.clone()
            };
            EffectLane {
                order,
                status,
                label: format!("{prefix}_{status_label}"),
            }
        })
        .collect();

    let mut headers: Vec<String> = vec!["MAIN".to_string(), "SP".to_string()];
    for index in 0..SLOT_COUNT {
        let slot = SlotId(index as u8);
        headers.push(format!("{slot}_ACT"));
        headers.push(format!("{slot}_HIT"));
        headers.push(format!("{slot}_EN"));
    }
    headers.push(format!("{}_HP", result.enemy_label));
    headers.push(format!("{}_PS", result.enemy_label));
    for lane in &lanes {
        headers.push(lane.label.clone());
    }

    let mut hit_counts: BTreeMap<(u32, usize), u32> = BTreeMap::new();
    let mut last_status: BTreeMap<(u32, u8, usize), LastStatusChange> = BTreeMap::new();
    for event in &result.events {
        match &event.kind {
            EventKind::Hit { slot, .. } => {
                if let Some(index) = slot.index() {
                    *hit_counts.entry((event.frame.0, index)).or_default() += 1;
                }
            }
            EventKind::StatusChanged {
                source_gear: _,
                target,
                status,
                kind,
                stacks_before,
                stacks_after,
                ..
            } => {
                last_status.insert(
                    (event.frame.0, target_order(*target), status.0),
                    LastStatusChange {
                        kind: *kind,
                        before: *stacks_before,
                        after: *stacks_after,
                    },
                );
            }
            _ => {}
        }
    }

    let mut rows: Vec<(u32, Vec<String>)> = Vec::new();
    for snapshot in &result.snapshots {
        if snapshot.frame < from || snapshot.frame >= to {
            continue;
        }
        let frame = snapshot.frame;
        let mut cells: Vec<String> = Vec::new();
        cells.push(snapshot.main.to_string());
        cells.push(snapshot.sp.to_string());
        for (index, actor) in snapshot.actors.iter().enumerate() {
            if !actor.occupied {
                cells.push(String::new());
                cells.push(String::new());
                cells.push(String::new());
                continue;
            }
            let action_cell = match &actor.action {
                None => String::new(),
                Some(action) if !action.segment_started => "^".to_string(),
                Some(action) if action.code == ActionCode::M => {
                    format!("M{}", action.segment + 1)
                }
                Some(action) => action.code.as_str().to_string(),
            };
            cells.push(action_cell);
            let count = hit_counts
                .get(&(frame.0, index))
                .copied()
                .unwrap_or_default();
            cells.push(if count == 0 {
                String::new()
            } else if count == 1 {
                "*".to_string()
            } else {
                format!("*{count}")
            });
            cells.push(fmt_number(actor.energy));
        }
        cells.push(fmt_number(snapshot.enemy.hp));
        cells.push(fmt_number(snapshot.enemy.poise));

        for lane in &lanes {
            let final_stacks = snapshot_lane_stacks(snapshot, lane);
            let last = last_status.get(&(frame.0, lane.order, lane.status.0));
            let token = effect_token(final_stacks, last);
            cells.push(token);
        }
        rows.push((frame.0, cells));
    }

    let max_header = headers
        .iter()
        .map(|header| header.chars().count())
        .max()
        .unwrap_or(0);
    let max_cell = rows
        .iter()
        .flat_map(|(_, cells)| cells.iter())
        .map(|cell| cell.chars().count())
        .max()
        .unwrap_or(0);
    let cell_width = 5usize.max(max_header).max(max_cell);
    let frame_width = 4usize.max(
        rows.iter()
            .map(|(frame, _)| frame.to_string().len())
            .max()
            .unwrap_or(0),
    );

    let mut out = String::new();
    out.push_str(&format!(
        "# xaihi track pack={} contract={} fps={} frames={}..{} random={}\n",
        result.pack_id,
        result.contract_version,
        result.fps,
        from,
        to,
        random_label(result.random)
    ));
    out.push_str("# legend: _ACT action | _HIT hit | _EN energy | _HP hp | _PS poise | MAIN current main | SP team skill points\n");
    out.push_str("# legend: ACT M1..Mn normal chain | H/P/F/D main-only | C/E/U skills | ^ continuing | HIT * hit | . empty; X shows in MAIN\n");
    out.push_str("# legend: effects +N applied | N active | ~N changed | -N removed; values are after frame end\n");

    let header_cells: Vec<String> = headers
        .iter()
        .map(|header| format!("{header:<cell_width$}"))
        .collect();
    let header_line = format!("{:<frame_width$} | {}", "F", header_cells.join(" | "));
    out.push_str(header_line.trim_end());
    out.push('\n');

    for (frame, cells) in rows {
        let frame_label = format!("{frame:0frame_width$}");
        let cells: Vec<String> = cells
            .iter()
            .map(|cell| pad_cell(cell, cell_width))
            .collect();
        out.push_str(&format!("{frame_label} | {}", cells.join(" | ")));
        out.push('\n');
    }
    out
}

fn pad_cell(cell: &str, width: usize) -> String {
    if cell.is_empty() {
        return ".".repeat(width);
    }
    let length = cell.chars().count();
    let mut padded = cell.to_string();
    if length < width {
        padded.push_str(&".".repeat(width - length));
    }
    padded
}

fn target_order(target: StatusTarget) -> u8 {
    match target {
        StatusTarget::Actor(slot) => slot.index().map(|index| index as u8).unwrap_or(3),
        StatusTarget::Enemy => 4,
    }
}

fn snapshot_lane_stacks(snapshot: &FrameSnapshot, lane: &EffectLane) -> Option<u32> {
    if lane.order < SLOT_COUNT as u8 {
        snapshot.actors[lane.order as usize]
            .statuses
            .iter()
            .find(|status| status.status == lane.status)
            .map(|status| status.stacks)
    } else {
        snapshot
            .enemy
            .statuses
            .iter()
            .find(|status| status.status == lane.status)
            .map(|status| status.stacks)
    }
}

fn effect_token(final_stacks: Option<u32>, last: Option<&LastStatusChange>) -> String {
    match (final_stacks, last) {
        (Some(stacks), Some(change)) if change.kind == StatusChangeKind::Applied => {
            format!("+{stacks}")
        }
        (Some(stacks), Some(_)) => format!("~{stacks}"),
        (Some(stacks), None) => stacks.to_string(),
        (None, Some(change)) => {
            let removed = change.before.saturating_sub(change.after);
            if removed == 0 {
                String::new()
            } else {
                format!("-{removed}")
            }
        }
        (None, None) => String::new(),
    }
}

pub fn render_summary(result: &SimResult, program: &Program) -> String {
    let mut out = String::new();
    out.push_str("xaihi summary\n");
    out.push_str(&format!("pack: {}\n", result.pack_id));
    out.push_str(&format!("contract: {}\n", result.contract_version));
    out.push_str(&format!("fps: {}\n", result.fps));
    out.push_str(&format!("frames: 0..{}\n", result.end_frame));
    out.push_str(&format!("random: {}\n", random_label(result.random)));
    if let Some(max) = program.team_sp_max {
        out.push_str(&format!("sp-max: {max}\n"));
    }
    if let Some(regen) = program.team_sp_regen {
        out.push_str(&format!(
            "sp-regen: {} per {} frames\n",
            regen.amount, regen.every_frames
        ));
    }

    out.push_str("commands:\n");
    for command in &result.commands {
        out.push_str(&format!(
            "  {}: {} -> {}\n",
            command.id,
            command_with_trigger(command),
            outcome_label(result, &command.outcome)
        ));
    }

    let resource_lines = effect_resource_lines(result);
    if !resource_lines.is_empty() {
        out.push_str("resources:\n");
        for line in resource_lines {
            out.push_str("  ");
            out.push_str(&line);
            out.push('\n');
        }
    }

    let cooldown_lines = cooldown_lines(result);
    if !cooldown_lines.is_empty() {
        out.push_str("cooldowns:\n");
        for line in cooldown_lines {
            out.push_str("  ");
            out.push_str(&line);
            out.push('\n');
        }
    }

    let effect_lines = effect_event_lines(result, program);
    if !effect_lines.is_empty() {
        out.push_str("effects:\n");
        for line in effect_lines {
            out.push_str("  ");
            out.push_str(&line);
            out.push('\n');
        }
    }

    if let Some(last) = result.snapshots.last() {
        out.push_str("final:\n");
        out.push_str(&format!("  sp: {}\n", last.sp));
        for (index, actor) in last.actors.iter().enumerate() {
            if actor.occupied {
                out.push_str(&format!(
                    "  {} energy: {}\n",
                    SlotId(index as u8),
                    fmt_number(actor.energy)
                ));
            }
        }
        out.push_str(&format!(
            "  {} hp: {} poise: {} broken: {}\n",
            result.enemy_label,
            fmt_number(last.enemy.hp),
            fmt_number(last.enemy.poise),
            last.enemy.broken
        ));
    }

    let (hits, damage, poise_damage) = damage_totals(result);
    out.push_str("totals:\n");
    out.push_str(&format!("  hits: {hits}\n"));
    out.push_str(&format!("  damage: {}\n", fmt_number(damage)));
    out.push_str(&format!("  poise damage: {}\n", fmt_number(poise_damage)));
    out
}

fn cooldown_lines(result: &SimResult) -> Vec<String> {
    let mut lines = Vec::new();
    for event in &result.events {
        match &event.kind {
            EventKind::CooldownStarted {
                slot,
                action,
                base_frames,
                delta_frames,
                ready_frame,
                command,
            } => lines.push(format!(
                "f{} {slot} {action} started base={base_frames} delta={delta_frames:+} ready={ready_frame} ({})",
                event.frame,
                command_id_label(result, *command)
            )),
            EventKind::CooldownReady {
                slot,
                action,
                command,
            } => lines.push(format!(
                "f{} {slot} {action} ready ({})",
                event.frame,
                command_id_label(result, *command)
            )),
            _ => {}
        }
    }
    lines
}

fn scope_label(scope: ResourceScope) -> String {
    match scope {
        ResourceScope::TeamSp => "sp".to_string(),
        ResourceScope::ActorEnergy(slot) => format!("{slot}.energy"),
    }
}

fn resource_reason_label(reason: ResourceReason) -> String {
    match reason {
        ResourceReason::ActionCost(action) => format!("cost({action})"),
        ResourceReason::HitGain(action) => format!("gain({action})"),
        ResourceReason::SpRegen => "sp-regen".to_string(),
    }
}

fn effect_resource_lines(result: &SimResult) -> Vec<String> {
    let mut lines = Vec::new();
    for event in &result.events {
        if let EventKind::ResourceChanged {
            scope,
            before,
            after,
            reason,
            source_command,
        } = &event.kind
        {
            if *reason == ResourceReason::SpRegen {
                continue;
            }
            let source = source_command
                .map(|command| format!(" ({})", command_id_label(result, command)))
                .unwrap_or_default();
            lines.push(format!(
                "f{} {} {}->{} {}{source}",
                event.frame,
                scope_label(*scope),
                fmt_number(*before),
                fmt_number(*after),
                resource_reason_label(*reason)
            ));
        }
    }
    lines
}

fn status_kind_label(kind: StatusChangeKind) -> &'static str {
    match kind {
        StatusChangeKind::Applied => "applied",
        StatusChangeKind::Refreshed => "refreshed",
        StatusChangeKind::Stacked => "stacked",
        StatusChangeKind::Consumed => "consumed",
        StatusChangeKind::Expired => "expired",
    }
}

fn effect_event_lines(result: &SimResult, program: &Program) -> Vec<String> {
    let mut lines = Vec::new();
    for event in &result.events {
        match &event.kind {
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
                let source = source_command
                    .map(|command| format!(" ({})", command_id_label(result, command)))
                    .unwrap_or_default();
                let expiry = expires_at
                    .map(|frame| format!("expires={frame}"))
                    .unwrap_or_else(|| "expires=none".to_string());
                lines.push(format!(
                    "f{} {} {} {} {stacks_before}->{stacks_after} {expiry}{source}",
                    event.frame,
                    status_target_label(result, *target),
                    status_id_label(program, *status),
                    status_kind_label(*kind)
                ));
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
                let source = source_command
                    .map(|command| format!(" ({})", command_id_label(result, command)))
                    .unwrap_or_default();
                lines.push(format!(
                    "f{} {} reaction {reaction_id} consumed={consumed} tag={tag} -> {} x{result_stacks}{source}",
                    event.frame,
                    status_target_label(result, *target),
                    status_id_label(program, *result_status)
                ));
            }
            EventKind::EnemyBroken { source_command } => {
                let source = source_command
                    .map(|command| format!(" ({})", command_id_label(result, command)))
                    .unwrap_or_default();
                lines.push(format!(
                    "f{} {} broken{source}",
                    event.frame, result.enemy_label
                ));
            }
            EventKind::ComboWindowOpened {
                slot,
                action,
                until,
                source_command,
            } => {
                let source = format!(" ({})", command_id_label(result, *source_command));
                lines.push(format!(
                    "f{} {slot} {action} combo-window-until={until}{source}",
                    event.frame
                ));
            }
            _ => {}
        }
    }
    lines
}

fn damage_totals(result: &SimResult) -> (usize, f64, f64) {
    let mut hits = 0usize;
    let mut damage = 0.0f64;
    let mut poise_damage = 0.0f64;
    for event in &result.events {
        if let EventKind::Hit {
            damage: hit_damage,
            poise_damage: hit_poise,
            ..
        } = &event.kind
        {
            hits += 1;
            damage += hit_damage;
            poise_damage += hit_poise;
        }
    }
    (hits, damage, poise_damage)
}
