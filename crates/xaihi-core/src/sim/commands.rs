use super::*;
impl Simulation<'_> {
    pub(super) fn phase_input(&mut self, frame: Frame) -> Result<(), SimError> {
        let count = self.input.commands.len();
        for command_index in 0..count {
            if self.outcomes[command_index].is_some()
                || self.releases.get(command_index).is_some_and(|f| frame < *f)
            {
                continue;
            }
            let kind = self.input.commands[command_index].kind;
            let trigger = self.input.commands[command_index].trigger;
            if !self.command_is_head(command_index, kind) {
                continue;
            }

            match trigger {
                CommandTrigger::At(scheduled) => {
                    if frame < scheduled {
                        continue;
                    }
                    if frame > scheduled {
                        let reason = BlockReason::AtMissed {
                            scheduled,
                            now: frame,
                        };
                        self.reject_command(command_index, frame, reason);
                        continue;
                    }
                    match self.check_command(kind, frame) {
                        Ok(()) => self.accept_command(command_index, kind, frame)?,
                        Err(reason) => self.reject_command(command_index, frame, reason),
                    }
                }
                CommandTrigger::WhenReady => match self.check_command(kind, frame) {
                    Ok(()) => self.accept_command(command_index, kind, frame)?,
                    Err(reason) => {
                        let spans = &mut self.waits[command_index];
                        if let Some(last) = spans.last_mut().filter(|w| {
                            w.until == frame
                                && (w.last == reason
                                    || matches!(
                                        (&w.last, &reason),
                                        (
                                            BlockReason::InsufficientSp { .. },
                                            BlockReason::InsufficientSp { .. }
                                        ) | (
                                            BlockReason::InsufficientEnergy { .. },
                                            BlockReason::InsufficientEnergy { .. }
                                        )
                                    ))
                        }) {
                            last.until = frame + 1;
                            last.last = reason.clone();
                        } else {
                            spans.push(WaitSpan {
                                start: frame,
                                until: frame + 1,
                                first: reason.clone(),
                                last: reason.clone(),
                            });
                        }
                        self.last_reason[command_index] = Some(reason);
                    }
                },
            }
        }
        Ok(())
    }

    fn command_is_head(&self, command_index: usize, kind: SimCommandKind) -> bool {
        let id = CommandId(command_index);
        match kind {
            SimCommandKind::Action { slot, .. } => slot
                .index()
                .is_some_and(|index| self.queues[index].front().copied() == Some(id)),
            SimCommandKind::Switch { .. } => self.switch_queue.front().copied() == Some(id),
        }
    }

    fn accept_command(
        &mut self,
        command_index: usize,
        kind: SimCommandKind,
        frame: Frame,
    ) -> Result<(), SimError> {
        match kind {
            SimCommandKind::Action { slot, action } => {
                let command = CommandId(command_index);
                let slot_index = slot
                    .index()
                    .ok_or_else(|| SimError::new(format!("invalid slot {slot}")))?;
                let operator_id = self.state.actors[slot_index]
                    .operator
                    .ok_or_else(|| SimError::new(format!("slot {slot} is empty")))?;
                let def = self
                    .program
                    .operator(operator_id)
                    .and_then(|operator| operator.action(action))
                    .ok_or_else(|| {
                        SimError::new(format!("action {action} for slot {slot} has no definition"))
                    })?;
                let ActionDef {
                    cost_sp,
                    cost_energy,
                    ..
                } = def;
                let cost_sp = *cost_sp;
                let cost_energy = *cost_energy;
                let total_duration = def.total_duration();
                let first_segment_duration =
                    def.segments
                        .first()
                        .map(|segment| segment.duration)
                        .ok_or_else(|| SimError::new("action has no segments"))?;

                let cooldown = self
                    .program
                    .effective_cooldown(operator_id, &self.state.actors[slot_index].gears, action)
                    .ok_or_else(|| SimError::new("action has no cooldown definition"))?;
                let cooldown_frames = cooldown.base_frames;
                let delta = cooldown.delta_frames;
                let cooldown_duration = cooldown.effective_frames;
                let cooldown_ready = self.cooldown_end(frame, cooldown_duration)?;
                let action_end = frame + total_duration;
                let segment_end = frame + first_segment_duration;

                let sp_before = self.state.sp;
                let energy_before = self.state.actors[slot_index].energy;
                self.state.sp = sp_before - cost_sp;
                let sp_after = self.state.sp;

                let energy_after = energy_before - cost_energy;
                {
                    let actor = &mut self.state.actors[slot_index];
                    actor.energy = energy_after;
                    actor.combo_ready_until[action.index()] = None;
                    actor.cooldowns[action.index()] =
                        (cooldown_duration > 0).then_some(ActiveCooldown {
                            ready: cooldown_ready,
                            command,
                        });
                    actor.action = Some(ActiveAction {
                        command,
                        action,
                        segment: 0,
                        segment_start: frame,
                        segment_end,
                        action_end,
                        segment_started_this_frame: true,
                    });
                }

                self.outcomes[command_index] = Some(CommandOutcome::Accepted {
                    frame,
                    action_end: Some(action_end),
                });
                self.pop_command(command_index, kind);

                self.sink.emit(
                    frame,
                    Phase::Input,
                    EventKind::CommandAccepted {
                        command,
                        code: CommandCode::Action(action),
                        slot: Some(slot),
                        target: None,
                    },
                );
                self.sink.emit(
                    frame,
                    Phase::Input,
                    EventKind::ActionStarted {
                        command,
                        slot,
                        action,
                        segment: 0,
                        action_end,
                        segment_end,
                    },
                );
                if cost_sp != 0 {
                    self.sink.emit(
                        frame,
                        Phase::Input,
                        EventKind::ResourceChanged {
                            scope: ResourceScope::TeamSp,
                            before: sp_before as f64,
                            after: sp_after as f64,
                            reason: ResourceReason::ActionCost(action),
                            source_command: Some(command),
                        },
                    );
                }
                if cost_energy != 0.0 {
                    self.sink.emit(
                        frame,
                        Phase::Input,
                        EventKind::ResourceChanged {
                            scope: ResourceScope::ActorEnergy(slot),
                            before: energy_before,
                            after: energy_after,
                            reason: ResourceReason::ActionCost(action),
                            source_command: Some(command),
                        },
                    );
                }
                if cooldown_duration > 0 {
                    self.sink.emit(
                        frame,
                        Phase::Input,
                        EventKind::CooldownStarted {
                            slot,
                            action,
                            base_frames: cooldown_frames,
                            delta_frames: delta,
                            ready_frame: cooldown_ready,
                            command,
                        },
                    );
                }
            }
            SimCommandKind::Switch { target } => {
                let command = CommandId(command_index);
                let from = self.state.main;
                self.state.main = target;
                self.outcomes[command_index] = Some(CommandOutcome::Accepted {
                    frame,
                    action_end: None,
                });
                self.pop_command(command_index, kind);
                self.sink.emit(
                    frame,
                    Phase::Input,
                    EventKind::CommandAccepted {
                        command,
                        code: CommandCode::Switch,
                        slot: None,
                        target: Some(target),
                    },
                );
                if from != target {
                    self.sink.emit(
                        frame,
                        Phase::Input,
                        EventKind::MainChanged {
                            from,
                            to: target,
                            command,
                        },
                    );
                }
            }
        }
        Ok(())
    }

    fn reject_command(&mut self, command_index: usize, frame: Frame, reason: BlockReason) {
        let command = CommandId(command_index);
        let kind = self.input.commands[command_index].kind;
        self.outcomes[command_index] = Some(CommandOutcome::Rejected {
            frame,
            reason: reason.clone(),
        });
        self.pop_command(command_index, kind);
        self.sink.emit(
            frame,
            Phase::Input,
            EventKind::CommandRejected {
                command,
                code: kind.code(),
                slot: kind.command_slot(),
                target: kind.target_slot(),
                reason,
            },
        );
    }

    fn pop_command(&mut self, command_index: usize, kind: SimCommandKind) {
        let id = CommandId(command_index);
        match kind {
            SimCommandKind::Action { slot, .. } => {
                if let Some(index) = slot.index() {
                    let queue = &mut self.queues[index];
                    debug_assert_eq!(queue.front().copied(), Some(id));
                    queue.pop_front();
                }
            }
            SimCommandKind::Switch { .. } => {
                debug_assert_eq!(self.switch_queue.front().copied(), Some(id));
                self.switch_queue.pop_front();
            }
        }
    }

    pub(super) fn finalize_outcomes(&mut self) {
        let count = self.input.commands.len();
        let end = self.input.end_frame;
        for command_index in 0..count {
            if self.outcomes[command_index].is_some() {
                continue;
            }
            let kind = self.input.commands[command_index].kind;
            let trigger = self.input.commands[command_index].trigger;
            let outcome = if self.command_is_head(command_index, kind) {
                match trigger {
                    CommandTrigger::WhenReady => CommandOutcome::NeverReady {
                        last_reason: self.last_reason[command_index].clone(),
                    },
                    CommandTrigger::At(scheduled) => {
                        if scheduled >= end {
                            CommandOutcome::NotReached {
                                reason: NotReachedReason::AtAfterEnd { scheduled, end },
                            }
                        } else {
                            CommandOutcome::NotReached {
                                reason: NotReachedReason::NotEvaluated,
                            }
                        }
                    }
                }
            } else {
                let blocker = match kind {
                    SimCommandKind::Action { slot, .. } => slot
                        .index()
                        .and_then(|index| self.queues[index].front().copied()),
                    SimCommandKind::Switch { .. } => self.switch_queue.front().copied(),
                };
                match blocker {
                    Some(blocker) => CommandOutcome::NotReached {
                        reason: NotReachedReason::BlockedByQueue { blocker },
                    },
                    None => CommandOutcome::NotReached {
                        reason: NotReachedReason::NotEvaluated,
                    },
                }
            };
            self.outcomes[command_index] = Some(outcome);
        }
    }

    pub(super) fn build_command_results(&self) -> Vec<CommandResult> {
        self.input
            .commands
            .iter()
            .enumerate()
            .map(|(index, command)| CommandResult {
                id: command.id.clone(),
                code: command.kind.code(),
                slot: command.kind.command_slot(),
                target: command.kind.target_slot(),
                trigger: command.trigger,
                outcome: self.outcomes[index]
                    .clone()
                    .unwrap_or(CommandOutcome::NotReached {
                        reason: NotReachedReason::NotEvaluated,
                    }),
            })
            .collect()
    }
}
