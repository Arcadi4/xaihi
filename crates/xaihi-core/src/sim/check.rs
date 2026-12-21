use super::*;
impl Simulation<'_> {
    pub(super) fn check_command(
        &self,
        kind: SimCommandKind,
        frame: Frame,
    ) -> Result<(), BlockReason> {
        let intervals = &self.program.timeline;
        if let Some(i) = intervals.get(intervals.partition_point(|i| i.end <= frame.0)) {
            if i.lock_inputs && i.start <= frame.0 {
                return Err(BlockReason::InputLocked {
                    until: Frame(i.end),
                });
            }
        }
        match kind {
            SimCommandKind::Action { slot, action } => self.check_action(slot, action, frame),
            SimCommandKind::Switch { target } => self.check_switch(target),
        }
    }

    fn check_action(
        &self,
        slot: SlotId,
        action: ActionCode,
        frame: Frame,
    ) -> Result<(), BlockReason> {
        let unavailable = BlockReason::ActionUnavailable { slot, action };
        let Some(slot_index) = slot.index() else {
            return Err(unavailable);
        };
        let actor = &self.state.actors[slot_index];
        let Some(operator_id) = actor.operator else {
            return Err(unavailable);
        };
        let Some(operator) = self.program.operator(operator_id) else {
            return Err(unavailable);
        };
        let Some(def) = operator.action(action) else {
            return Err(unavailable);
        };

        if action.is_main_only() && slot != self.state.main {
            return Err(BlockReason::NotMain {
                main: self.state.main,
            });
        }
        if let Some(active) = actor.action.as_ref() {
            return Err(BlockReason::ActorBusy {
                action: active.action,
                until: active.action_end,
            });
        }
        if let Some(cooldown) = actor.cooldowns[action.index()].as_ref() {
            if cooldown.ready > frame {
                return Err(BlockReason::OnCooldown {
                    action,
                    ready_at: cooldown.ready,
                });
            }
        }
        if def.requirement.is_some() {
            let ready = actor.combo_ready_until[action.index()].is_some_and(|until| frame < until);
            if !ready {
                return Err(BlockReason::ComboNotReady { action });
            }
        }
        if self.state.sp < def.cost_sp {
            return Err(BlockReason::InsufficientSp {
                need: def.cost_sp,
                have: self.state.sp,
            });
        }
        if actor.energy < def.cost_energy {
            return Err(BlockReason::InsufficientEnergy {
                need: def.cost_energy,
                have: actor.energy,
            });
        }
        Ok(())
    }

    fn check_switch(&self, target: SlotId) -> Result<(), BlockReason> {
        let Some(index) = target.index() else {
            return Err(BlockReason::InvalidTarget { target });
        };
        if self.state.actors[index].operator.is_none() {
            return Err(BlockReason::InvalidTarget { target });
        }
        Ok(())
    }
}
