use super::*;

#[derive(Clone, Debug, Default)]
pub(super) struct Listener {
    pub(super) ready: Frame,
    last_cast: Option<CommandId>,
}

pub(super) struct HitContext {
    pub source: usize,
    pub action: ActionCode,
    pub command: CommandId,
    pub main_final: bool,
}

impl HitContext {
    fn matches(&self, owner: usize, action: ActionCode, ally: bool) -> bool {
        self.action == action && (self.source != owner) == ally
    }

    fn window(&self, owner: usize, req: ActionRequirement) -> Option<u32> {
        match req {
            ActionRequirement::MainFinalStrike { window_frames } if self.main_final => {
                Some(window_frames)
            }
            ActionRequirement::AllyComboHit { window_frames }
                if self.matches(owner, ActionCode::E, true) =>
            {
                Some(window_frames)
            }
            _ => None,
        }
    }
}

impl Simulation<'_> {
    pub(super) fn on_hit(&mut self, frame: Frame, hit: HitContext) -> Result<(), SimError> {
        let command = hit.command;
        let mut gains = Vec::new();
        for (owner, actor) in self.state.actors.iter_mut().enumerate() {
            for (gear, listener) in actor.gears.iter().zip(&mut actor.triggers) {
                let Some(rule) = self.program.gear(*gear).and_then(|g| g.trigger.as_ref()) else {
                    continue;
                };
                if !hit.matches(owner, rule.action, rule.ally)
                    || rule
                        .requires_status
                        .is_some_and(|id| !actor.statuses.items.iter().any(|s| s.status == id))
                    || frame < listener.ready
                    || (rule.once_per_cast && listener.last_cast == Some(command))
                {
                    continue;
                }
                if rule.energy_gain > 0. {
                    gains.push((owner, rule.energy_gain));
                }
                listener.ready = Frame(
                    crate::timeline::deadline(
                        &self.program.timeline,
                        frame.0,
                        rule.cooldown,
                        |i| i.cooldown_percent,
                    )
                    .ok_or_else(|| SimError::new("gear cooldown exceeds frame range"))?,
                );
                listener.last_cast = Some(command);
                let target = StatusTarget::Actor(SlotId(owner as u8));
                apply_status(
                    self.program,
                    &mut actor.statuses,
                    target,
                    rule.status,
                    1,
                    frame,
                    Some(command),
                    Some(*gear),
                    &mut self.sink,
                )?;
                resolve_reactions(
                    self.program,
                    &mut actor.statuses,
                    target,
                    frame,
                    Some(command),
                    &mut self.sink,
                )?;
            }
        }
        for (owner, gain) in gains {
            self.add_energy(frame, owner, SlotId(owner as u8), gain, hit.action, command);
        }
        if !hit.main_final && hit.action != ActionCode::E {
            return Ok(());
        }
        self.open_windows(frame, command, |owner, req| hit.window(owner, req))
    }

    pub(super) fn open_windows(
        &mut self,
        frame: Frame,
        command: CommandId,
        window: impl Fn(usize, ActionRequirement) -> Option<u32>,
    ) -> Result<(), SimError> {
        for (owner, actor) in self.state.actors.iter_mut().enumerate() {
            let Some(op) = actor.operator.and_then(|id| self.program.operator(id)) else {
                continue;
            };
            for code in ActionCode::ALL {
                let Some(length) = op
                    .action(code)
                    .and_then(|a| a.requirement)
                    .and_then(|req| window(owner, req))
                else {
                    continue;
                };
                let until = Frame(
                    crate::timeline::deadline(&self.program.timeline, frame.0, length, |i| {
                        i.window_percent
                    })
                    .ok_or_else(|| SimError::new("window exceeds frame range"))?,
                );
                actor.combo_ready_until[code.index()] = Some(until);
                self.sink.emit(
                    frame,
                    Phase::Resolution,
                    EventKind::ComboWindowOpened {
                        slot: SlotId(owner as u8),
                        action: code,
                        until,
                        source_command: command,
                    },
                );
            }
        }
        Ok(())
    }
}
