use super::*;
impl Simulation<'_> {
    pub(super) fn phase_resolution(&mut self, frame: Frame) -> Result<(), SimError> {
        for index in 0..SLOT_COUNT {
            let slot = SlotId(index as u8);
            let due_hits = {
                let actor = &self.state.actors[index];
                let Some(active) = actor.action.as_ref() else {
                    continue;
                };
                let Some(operator_id) = actor.operator else {
                    continue;
                };
                let Some(operator) = self.program.operator(operator_id) else {
                    continue;
                };
                let Some(def) = operator.action(active.action) else {
                    continue;
                };
                let Some(segment) = def.segments.get(active.segment) else {
                    continue;
                };
                let hits: Vec<HitDef> = segment
                    .hits
                    .iter()
                    .filter(|hit| active.segment_start.0 + hit.at == frame.0)
                    .cloned()
                    .collect();
                if hits.is_empty() {
                    continue;
                }

                (hits, active.command, active.action, active.segment)
            };

            let (hits, command, action, segment) = due_hits;
            for hit in hits {
                self.resolve_hit(frame, index, slot, command, action, segment, &hit)?;
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_hit(
        &mut self,
        frame: Frame,
        slot_index: usize,
        slot: SlotId,
        command: CommandId,
        action: ActionCode,
        segment: usize,
        hit: &HitDef,
    ) -> Result<(), SimError> {
        let (factor, crit) = match hit.crit.as_ref() {
            None => (1.0, None),
            Some(spec) => match self.input.random {
                RandomMode::Expected => (1.0 + spec.rate * spec.damage, None),
                RandomMode::Seeded(_) => {
                    let did_crit = if spec.rate <= 0.0 {
                        false
                    } else if spec.rate >= 1.0 {
                        true
                    } else {
                        self.rng.next_unit() < spec.rate
                    };
                    (
                        if did_crit { 1.0 + spec.damage } else { 1.0 },
                        Some(did_crit),
                    )
                }
            },
        };
        let actor = &self.state.actors[slot_index];
        let modifiers: Vec<_> = actor
            .statuses
            .items
            .iter()
            .filter(|s| {
                self.program
                    .status(s.status)
                    .is_some_and(|d| d.attack_flat != 0. || d.attack_percent != 0.)
            })
            .map(|s| (s.status, s.stacks))
            .collect();
        let attack = self
            .program
            .attack_with_statuses(
                actor.operator.expect("occupied"),
                &actor.gears,
                modifiers.iter().copied(),
            )
            .ok_or_else(|| SimError::new("invalid attack source"))?;
        let damage = attack * hit.coeff * factor;
        if !damage.is_finite() {
            return Err(SimError::new("non-finite damage"));
        }

        let (hp_after, poise_after, broke_now) = {
            let enemy = &mut self.state.enemy;
            enemy.hp = (enemy.hp - damage).max(0.0);
            enemy.poise = (enemy.poise - hit.poise).max(0.0);
            let broke_now = !enemy.broken && enemy.poise <= 0.0;
            if broke_now {
                enemy.broken = true;
            }
            (enemy.hp, enemy.poise, broke_now)
        };

        self.sink.emit(
            frame,
            Phase::Resolution,
            EventKind::Hit {
                attack,
                coeff: hit.coeff,
                factor,
                modifiers,
                command,
                slot,
                action,
                segment,
                damage,
                poise_damage: hit.poise,
                crit,
                hp_after,
                poise_after,
            },
        );
        if broke_now {
            self.sink.emit(
                frame,
                Phase::Resolution,
                EventKind::EnemyBroken {
                    source_command: Some(command),
                },
            );
        }

        let program = self.program;
        if let Some(status) = hit.consume_enemy {
            status::consume_stacks(
                &mut self.state.enemy.statuses,
                |id| id == status,
                u32::MAX,
                StatusTarget::Enemy,
                frame,
                Some(command),
                &mut self.sink,
            );
        }
        for apply in &hit.statuses {
            let (container, target) = match apply.target {
                EffectTarget::Enemy => (&mut self.state.enemy.statuses, StatusTarget::Enemy),
                EffectTarget::SelfActor => (
                    &mut self.state.actors[slot_index].statuses,
                    StatusTarget::Actor(slot),
                ),
            };
            let (before, after) = apply_status(
                program,
                container,
                target,
                apply.status,
                apply.stacks,
                frame,
                Some(command),
                None,
                &mut self.sink,
            )?;
            resolve_reactions(
                program,
                container,
                target,
                frame,
                Some(command),
                &mut self.sink,
            )?;
            // The crossing happened on application, even if a reaction then consumed it.
            if apply.target == EffectTarget::Enemy && before < after {
                self.open_windows(frame, command, |_, req| match req {
                    ActionRequirement::EnemyStacksReached {
                        status,
                        stacks,
                        window_frames,
                    } if status == apply.status && before < stacks && stacks <= after => {
                        Some(window_frames)
                    }
                    _ => None,
                })?;
            }
        }

        self.on_hit(
            frame,
            triggers::HitContext {
                source: slot_index,
                action,
                command,
                main_final: hit.final_strike && slot == self.state.main,
            },
        )?;
        if hit.sp_gain != 0 {
            let before = self.state.sp;
            let max = self.program.team_sp_max.unwrap_or(i64::MAX);
            let after = before.saturating_add(hit.sp_gain).min(max);
            self.state.sp_lost = self
                .state
                .sp_lost
                .saturating_add(hit.sp_gain.saturating_sub(after - before).max(0) as u64);
            if after != before {
                self.state.sp = after;
                self.sink.emit(
                    frame,
                    Phase::Resolution,
                    EventKind::ResourceChanged {
                        scope: ResourceScope::TeamSp,
                        before: before as f64,
                        after: after as f64,
                        reason: ResourceReason::HitGain(action),
                        source_command: Some(command),
                    },
                );
            }
        }
        if hit.energy_gain != 0.0 {
            self.add_energy(frame, slot_index, slot, hit.energy_gain, action, command);
        }
        if hit.team_energy_gain != 0.0 {
            for actor_index in 0..SLOT_COUNT {
                if self.state.actors[actor_index].operator.is_none() {
                    continue;
                }
                self.add_energy(
                    frame,
                    actor_index,
                    SlotId(actor_index as u8),
                    hit.team_energy_gain,
                    action,
                    command,
                );
            }
        }
        Ok(())
    }

    pub(super) fn add_energy(
        &mut self,
        frame: Frame,
        actor_index: usize,
        slot: SlotId,
        amount: f64,
        action: ActionCode,
        command: CommandId,
    ) {
        let actor = &mut self.state.actors[actor_index];
        let Some(operator_id) = actor.operator else {
            return;
        };
        let max = self
            .program
            .operator(operator_id)
            .and_then(|operator| operator.energy_max)
            .unwrap_or(f64::INFINITY);
        let before = actor.energy;
        let after = (before + amount).min(max);
        self.state.energy_lost[actor_index] += (before + amount - max).max(0.);
        if after == before {
            return;
        }
        actor.energy = after;
        self.sink.emit(
            frame,
            Phase::Resolution,
            EventKind::ResourceChanged {
                scope: ResourceScope::ActorEnergy(slot),
                before,
                after,
                reason: ResourceReason::HitGain(action),
                source_command: Some(command),
            },
        );
    }
}
