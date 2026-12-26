use crate::ids::{ACTION_COUNT, ActionCode, EnemyId, GearId, OperatorId, ReactionId, StatusId};

/// Time domain declared by a definition. v1 implements only `Timeline`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockDomain {
    Timeline,
    GlobalScaled,
    ActorLocal,
    ActionLocal,
    ProjectileLocal,
}

impl ClockDomain {
    pub fn is_supported_in_v1(self) -> bool {
        matches!(self, ClockDomain::Timeline)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RandomMode {
    Expected,
    Seeded(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackPolicy {
    Refresh,
    Stack,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CritSpec {
    pub rate: f64,
    pub damage: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectTarget {
    Enemy,
    SelfActor,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StatusApplyDef {
    pub status: StatusId,
    pub stacks: u32,
    pub target: EffectTarget,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HitDef {
    /// Offset within the containing action segment.
    pub at: u32,
    pub coeff: f64,
    pub poise: f64,
    pub sp_gain: i64,
    pub energy_gain: f64,
    /// Ultimate energy given to every occupied actor on this hit.
    pub team_energy_gain: f64,
    pub crit: Option<CritSpec>,
    /// Drain the existing enemy stacks before this hit applies new statuses.
    pub consume_enemy: Option<StatusId>,
    pub statuses: Vec<StatusApplyDef>,
    /// Marks this hit as the main operator's Final Strike. Data-driven so
    /// combo triggers stay content definitions, not character branches.
    pub final_strike: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SegmentDef {
    pub duration: u32,
    pub hits: Vec<HitDef>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActionDef {
    pub code: ActionCode,
    /// Human-readable caveat shown by data/inspect tools. Never used as a rule.
    pub note: Option<String>,
    /// Optional event that opens the action window.
    pub requirement: Option<ActionRequirement>,
    pub clock: ClockDomain,
    pub cooldown_clock: ClockDomain,
    pub cooldown_frames: u32,
    pub cost_sp: i64,
    pub cost_energy: f64,
    pub segments: Vec<SegmentDef>,
}

/// A combat availability condition checked when starting an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionRequirement {
    /// The action is available for a window after the current main operator
    /// lands a hit marked `final_strike`.
    MainFinalStrike { window_frames: u32 },
    /// The action is available for a window after another operator's combo
    /// skill lands a hit.
    AllyComboHit { window_frames: u32 },
    /// A direct hit raises this enemy status from below the threshold to at least it.
    EnemyStacksReached {
        status: StatusId,
        stacks: u32,
        window_frames: u32,
    },
}

impl ActionDef {
    pub fn total_duration(&self) -> u32 {
        self.segments.iter().map(|segment| segment.duration).sum()
    }
}

/// Cooldown facts for one action in one slot build. The effective value is the
/// base cooldown plus all gear deltas for the action, clamped to zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveCooldown {
    pub base_frames: u32,
    pub delta_frames: i32,
    pub effective_frames: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OperatorDef {
    pub id: String,
    pub name: String,
    pub rarity: Option<u8>,
    pub element: Option<String>,
    pub profession: Option<String>,
    pub weapon_type: Option<String>,
    pub attack: f64,
    pub energy_max: Option<f64>,
    /// Indexed by `ActionCode::index()`.
    pub actions: Vec<Option<ActionDef>>,
}

impl OperatorDef {
    pub fn action(&self, code: ActionCode) -> Option<&ActionDef> {
        self.actions
            .get(code.index())
            .and_then(|slot| slot.as_ref())
    }
}

/// Fixed-period team SP regeneration declared by a pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpRegen {
    pub amount: i64,
    pub every_frames: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StatusDef {
    pub attack_flat: f64,
    pub attack_percent: f64,
    pub id: String,
    pub name: String,
    pub tags: Vec<String>,
    pub max_stacks: u32,
    pub stack_policy: StackPolicy,
    pub duration_frames: u32,
    pub clock: ClockDomain,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReactionDef {
    pub id: String,
    pub trigger_tag: String,
    pub threshold: u32,
    pub consume: u32,
    pub result_status: StatusId,
    pub result_stacks: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CooldownDeltaDef {
    pub action: ActionCode,
    pub delta_frames: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HitTrigger {
    pub requires_status: Option<StatusId>,
    pub energy_gain: f64,
    pub action: ActionCode,
    pub ally: bool,
    pub once_per_cast: bool,
    pub cooldown: u32,
    pub status: StatusId,
}
#[derive(Clone, Debug, PartialEq)]
pub struct GearDef {
    pub trigger: Option<HitTrigger>,
    pub id: String,
    pub name: String,
    pub cooldown_deltas: Vec<CooldownDeltaDef>,
    /// Flat attack added before the percentage multiplier.
    pub attack_flat: f64,
    /// Attack bonus as a fraction (0.1 = +10%).
    pub attack_percent: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnemyDef {
    pub id: String,
    pub name: String,
    pub hp: f64,
    pub poise: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetDef {
    pub id: String,
    pub name: String,
    pub effect_summary: String,
    pub members: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub timeline: Vec<crate::timeline::Interval>,
    pub pack_id: String,
    pub fps: u32,
    pub operators: Vec<OperatorDef>,
    pub statuses: Vec<StatusDef>,
    pub reactions: Vec<ReactionDef>,
    pub gear: Vec<GearDef>,
    pub enemies: Vec<EnemyDef>,
    pub sets: Vec<SetDef>,
    pub team_sp_max: Option<i64>,
    pub team_sp_regen: Option<SpRegen>,
    /// Human-readable source and evidence notes declared by the pack.
    pub provenance: Vec<String>,
}

impl Program {
    pub fn operator(&self, id: OperatorId) -> Option<&OperatorDef> {
        self.operators.get(id.0)
    }

    pub fn status(&self, id: StatusId) -> Option<&StatusDef> {
        self.statuses.get(id.0)
    }

    pub fn gear(&self, id: GearId) -> Option<&GearDef> {
        self.gear.get(id.0)
    }

    pub fn enemy(&self, id: EnemyId) -> Option<&EnemyDef> {
        self.enemies.get(id.0)
    }

    pub fn operator_index(&self, id: &str) -> Option<OperatorId> {
        self.operators
            .iter()
            .position(|operator| operator.id == id)
            .map(OperatorId)
    }

    pub fn status_index(&self, id: &str) -> Option<StatusId> {
        self.statuses
            .iter()
            .position(|status| status.id == id)
            .map(StatusId)
    }

    pub fn gear_index(&self, id: &str) -> Option<GearId> {
        self.gear.iter().position(|gear| gear.id == id).map(GearId)
    }

    pub fn enemy_index(&self, id: &str) -> Option<EnemyId> {
        self.enemies
            .iter()
            .position(|enemy| enemy.id == id)
            .map(EnemyId)
    }

    pub fn set_index(&self, id: &str) -> Option<usize> {
        self.sets.iter().position(|set| set.id == id)
    }

    pub fn reaction_index(&self, id: &str) -> Option<ReactionId> {
        self.reactions
            .iter()
            .position(|reaction| reaction.id == id)
            .map(ReactionId)
    }

    /// Effective cooldown for one action of one occupied slot. Unknown gear
    /// references are ignored here, matching the simulator's runtime lookup;
    /// callers should have validated gear references first.
    pub fn effective_cooldown(
        &self,
        operator: OperatorId,
        gears: &[GearId],
        action: ActionCode,
    ) -> Option<EffectiveCooldown> {
        let base_frames = self.operator(operator)?.action(action)?.cooldown_frames;
        let mut delta_frames: i32 = 0;
        for gear_id in gears {
            if let Some(gear) = self.gear(*gear_id) {
                for modifier in &gear.cooldown_deltas {
                    if modifier.action == action {
                        delta_frames = delta_frames.saturating_add(modifier.delta_frames);
                    }
                }
            }
        }
        let effective_frames = (i64::from(base_frames) + i64::from(delta_frames)).max(0) as u32;
        Some(EffectiveCooldown {
            base_frames,
            delta_frames,
            effective_frames,
        })
    }

    /// Effective attack for one occupied slot after its gear's flat and
    /// percentage attack modifiers: `(base + flat) * (1 + percent)`.
    pub fn effective_attack(&self, operator: OperatorId, gears: &[GearId]) -> Option<f64> {
        self.attack_with_statuses(operator, gears, std::iter::empty())
    }

    pub fn attack_with_statuses(
        &self,
        operator: OperatorId,
        gears: &[GearId],
        statuses: impl Iterator<Item = (StatusId, u32)>,
    ) -> Option<f64> {
        let base = self.operator(operator)?.attack;
        let mut flat = 0.0f64;
        let mut percent = 0.0f64;
        for gear_id in gears {
            if let Some(gear) = self.gear(*gear_id) {
                flat += gear.attack_flat;
                percent += gear.attack_percent;
            }
        }
        for (id, count) in statuses {
            let status = self.status(id)?;
            flat += status.attack_flat * f64::from(count);
            percent += status.attack_percent * f64::from(count);
        }
        Some((base + flat).max(0.0) * (1.0 + percent).max(0.0))
    }

    /// Guard used by the core and loader; the CLI performs richer message-level
    /// validation before calling the simulator.
    pub fn validate_structure(&self) -> Result<(), String> {
        crate::timeline::validate(&self.timeline)?;
        if self.fps == 0 {
            return Err("fps must be positive".to_string());
        }
        if self.operators.is_empty() {
            return Err("program has no operators".to_string());
        }
        if self.enemies.is_empty() {
            return Err("program has no enemies".to_string());
        }
        for operator in &self.operators {
            if operator.actions.len() != ACTION_COUNT {
                return Err(format!(
                    "operator {} has {} action slots, expected {}",
                    operator.id,
                    operator.actions.len(),
                    ACTION_COUNT
                ));
            }
            for action in operator.actions.iter().flatten() {
                if action.segments.is_empty() {
                    return Err(format!(
                        "operator {} action {} has no segments",
                        operator.id, action.code
                    ));
                }
                if action.code != ActionCode::M && action.segments.len() != 1 {
                    return Err(format!(
                        "operator {} action {} must have exactly one segment in v1",
                        operator.id, action.code
                    ));
                }
                if !action.clock.is_supported_in_v1() || !action.cooldown_clock.is_supported_in_v1()
                {
                    return Err(format!(
                        "operator {} action {} uses an unsupported clock domain",
                        operator.id, action.code
                    ));
                }
                if action.cost_sp < 0 || action.cost_energy < 0.0 {
                    return Err(format!(
                        "operator {} action {} has a negative cost",
                        operator.id, action.code
                    ));
                }
                if let Some(requirement) = &action.requirement {
                    let window_frames = match requirement {
                        ActionRequirement::MainFinalStrike { window_frames }
                        | ActionRequirement::AllyComboHit { window_frames } => window_frames,
                        ActionRequirement::EnemyStacksReached {
                            status,
                            stacks,
                            window_frames,
                        } => {
                            if *stacks == 0
                                || self.status(*status).is_none_or(|s| *stacks > s.max_stacks)
                            {
                                return Err(format!(
                                    "operator {} action {} has invalid stack threshold",
                                    operator.id, action.code
                                ));
                            }
                            window_frames
                        }
                    };
                    if *window_frames == 0 {
                        return Err(format!(
                            "operator {} action {} has a zero-length combo window",
                            operator.id, action.code
                        ));
                    }
                }
                for segment in &action.segments {
                    if segment.duration == 0 {
                        return Err(format!(
                            "operator {} action {} has a zero-duration segment",
                            operator.id, action.code
                        ));
                    }
                    for hit in &segment.hits {
                        if hit.at >= segment.duration {
                            return Err(format!(
                                "operator {} action {} has a hit outside its segment",
                                operator.id, action.code
                            ));
                        }
                        if hit.coeff < 0.0
                            || hit.poise < 0.0
                            || hit.energy_gain < 0.0
                            || hit.team_energy_gain < 0.0
                            || hit.crit.as_ref().is_some_and(|crit| {
                                !(0.0..=1.0).contains(&crit.rate) || crit.damage < 0.0
                            })
                        {
                            return Err(format!(
                                "operator {} action {} has invalid hit parameters",
                                operator.id, action.code
                            ));
                        }
                        if hit
                            .consume_enemy
                            .is_some_and(|id| self.status(id).is_none())
                        {
                            return Err(format!(
                                "operator {} action {} consumes unknown status",
                                operator.id, action.code
                            ));
                        }
                        for apply in &hit.statuses {
                            if apply.stacks == 0 || apply.status.0 >= self.statuses.len() {
                                return Err(format!(
                                    "operator {} action {} has an invalid status application",
                                    operator.id, action.code
                                ));
                            }
                        }
                    }
                }
            }
        }
        for (index, status) in self.statuses.iter().enumerate() {
            if status.max_stacks == 0
                || status.duration_frames == 0
                || !status.clock.is_supported_in_v1()
            {
                return Err(format!("status {} has invalid parameters", status.id));
            }
            if self.statuses[..index]
                .iter()
                .any(|other| other.id == status.id)
            {
                return Err(format!("duplicate status id {}", status.id));
            }
        }
        for reaction in &self.reactions {
            if reaction.threshold == 0
                || reaction.consume == 0
                || reaction.result_stacks == 0
                || reaction.result_status.0 >= self.statuses.len()
                || reaction.trigger_tag.is_empty()
            {
                return Err(format!("reaction {} has invalid parameters", reaction.id));
            }
        }
        for enemy in &self.enemies {
            if enemy.hp < 0.0 || enemy.poise < 0.0 {
                return Err(format!("enemy {} has negative hp or poise", enemy.id));
            }
        }
        for status in &self.statuses {
            if !status.attack_flat.is_finite() || !status.attack_percent.is_finite() {
                return Err(format!("status {} has non-finite modifiers", status.id));
            }
        }
        for gear in &self.gear {
            if let Some(trigger) = &gear.trigger {
                if !trigger.energy_gain.is_finite() || trigger.energy_gain < 0. {
                    return Err(format!("gear {} invalid energy gain", gear.id));
                }
                if self.status(trigger.status).is_none()
                    || trigger
                        .requires_status
                        .is_some_and(|id| self.status(id).is_none())
                {
                    return Err(format!("gear {} has invalid status", gear.id));
                }
            }
            if !gear.attack_flat.is_finite() || !gear.attack_percent.is_finite() {
                return Err(format!("gear {} has non-finite attack modifiers", gear.id));
            }
        }
        for operator in &self.operators {
            if operator.energy_max.is_some_and(|max| max <= 0.0) {
                return Err(format!(
                    "operator {} energy_max must be positive",
                    operator.id
                ));
            }
        }
        if self.team_sp_max.is_some_and(|max| max <= 0) {
            return Err("team SP max must be positive".to_string());
        }
        if let Some(regen) = self.team_sp_regen {
            if regen.amount <= 0 || regen.every_frames == 0 {
                return Err("team SP regeneration must be positive".to_string());
            }
        }
        Ok(())
    }
}
