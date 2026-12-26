use super::*;
pub(super) fn expire_statuses(
    container: &mut StatusContainer,
    target: StatusTarget,
    frame: Frame,
    sink: &mut EventSink,
) {
    let mut index = 0;
    while index < container.items.len() {
        if container.items[index].expires_at <= frame {
            let instance = container.items.remove(index);
            sink.emit(
                frame,
                Phase::Clock,
                EventKind::StatusChanged {
                    source_gear: None,
                    target,
                    status: instance.status,
                    kind: StatusChangeKind::Expired,
                    stacks_before: instance.stacks,
                    stacks_after: 0,
                    expires_at: None,
                    source_command: None,
                },
            );
        } else {
            index += 1;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn apply_status(
    program: &Program,
    container: &mut StatusContainer,
    target: StatusTarget,
    status: StatusId,
    add_stacks: u32,
    frame: Frame,
    source: Option<CommandId>,
    source_gear: Option<GearId>,
    sink: &mut EventSink,
) -> Result<(u32, u32), SimError> {
    let Some(def) = program.status(status) else {
        return Err(SimError::new("status reference is out of range"));
    };
    let StatusDef {
        max_stacks,
        stack_policy,
        duration_frames,
        ..
    } = *def;
    let add = add_stacks.max(1);
    let expires_at = Frame(
        frame
            .0
            .checked_add(duration_frames)
            .ok_or_else(|| SimError::new("status expiry exceeds frame range"))?,
    );

    if let Some(index) = container
        .items
        .iter()
        .position(|instance| instance.status == status)
    {
        let before = container.items[index].stacks;
        let (after, kind) = match stack_policy {
            StackPolicy::Refresh => (before, StatusChangeKind::Refreshed),
            StackPolicy::Stack => {
                let after = before.saturating_add(add).min(max_stacks.max(1));
                let kind = if after > before {
                    StatusChangeKind::Stacked
                } else {
                    StatusChangeKind::Refreshed
                };
                (after, kind)
            }
        };
        container.items[index].stacks = after;
        container.items[index].expires_at = expires_at;
        sink.emit(
            frame,
            Phase::Resolution,
            EventKind::StatusChanged {
                source_gear,
                target,
                status,
                kind,
                stacks_before: before,
                stacks_after: after,
                expires_at: Some(expires_at),
                source_command: source,
            },
        );
        Ok((before, after))
    } else {
        let after = add.min(max_stacks.max(1));
        let position = container
            .items
            .partition_point(|instance| instance.status.0 < status.0);
        container.items.insert(
            position,
            StatusInstance {
                status,
                stacks: after,
                expires_at,
            },
        );
        sink.emit(
            frame,
            Phase::Resolution,
            EventKind::StatusChanged {
                source_gear,
                target,
                status,
                kind: StatusChangeKind::Applied,
                stacks_before: 0,
                stacks_after: after,
                expires_at: Some(expires_at),
                source_command: source,
            },
        );
        Ok((0, after))
    }
}

fn total_stacks_with_tag(container: &StatusContainer, program: &Program, tag: &str) -> u32 {
    container
        .items
        .iter()
        .filter(|instance| {
            program
                .status(instance.status)
                .is_some_and(|def| def.tags.iter().any(|candidate| candidate == tag))
        })
        .fold(0u32, |total, instance| {
            total.saturating_add(instance.stacks)
        })
}

pub(super) fn consume_stacks(
    container: &mut StatusContainer,
    matches: impl Fn(StatusId) -> bool,
    mut remaining: u32,
    target: StatusTarget,
    frame: Frame,
    source: Option<CommandId>,
    sink: &mut EventSink,
) -> u32 {
    let mut consumed = 0u32;
    let mut index = 0;
    while index < container.items.len() && remaining > 0 {
        let status = container.items[index].status;
        if !matches(status) {
            index += 1;
            continue;
        }
        let before = container.items[index].stacks;
        let take = before.min(remaining);
        if take == 0 {
            index += 1;
            continue;
        }
        let after = before - take;
        let expires_at = container.items[index].expires_at;
        let removed = after == 0;
        if removed {
            container.items.remove(index);
        } else {
            container.items[index].stacks = after;
        }
        sink.emit(
            frame,
            Phase::Resolution,
            EventKind::StatusChanged {
                source_gear: None,
                target,
                status,
                kind: StatusChangeKind::Consumed,
                stacks_before: before,
                stacks_after: after,
                expires_at: (!removed).then_some(expires_at),
                source_command: source,
            },
        );
        remaining -= take;
        consumed = consumed.saturating_add(take);
        if !removed {
            index += 1;
        }
    }
    consumed
}

pub(super) fn resolve_reactions(
    program: &Program,
    container: &mut StatusContainer,
    target: StatusTarget,
    frame: Frame,
    source: Option<CommandId>,
    sink: &mut EventSink,
) -> Result<(), SimError> {
    const MAX_REACTION_STEPS: usize = 64;
    for _ in 0..MAX_REACTION_STEPS {
        let mut triggered = false;
        for (index, reaction) in program.reactions.iter().enumerate() {
            let total = total_stacks_with_tag(container, program, &reaction.trigger_tag);
            if total < reaction.threshold {
                continue;
            }
            let consumed = reaction.consume.min(total);
            sink.emit(
                frame,
                Phase::Resolution,
                EventKind::ReactionTriggered {
                    target,
                    reaction: ReactionId(index),
                    tag: reaction.trigger_tag.clone(),
                    consumed,
                    result_status: reaction.result_status,
                    result_stacks: reaction.result_stacks,
                    source_command: source,
                },
            );
            consume_stacks(
                container,
                |id| {
                    program
                        .status(id)
                        .is_some_and(|def| def.tags.contains(&reaction.trigger_tag))
                },
                consumed,
                target,
                frame,
                source,
                sink,
            );
            apply_status(
                program,
                container,
                target,
                reaction.result_status,
                reaction.result_stacks,
                frame,
                source,
                None,
                sink,
            )?;
            triggered = true;
            break;
        }
        if !triggered {
            return Ok(());
        }
    }
    Err(SimError::new("reaction step limit exceeded"))
}
