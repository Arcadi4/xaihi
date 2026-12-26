mod commands;
mod hits;
mod status;
use status::{apply_status, expire_statuses, resolve_reactions};
mod check;
mod triggers;
use std::collections::{BTreeSet, VecDeque};
use std::fmt;

use crate::defs::{
    ActionDef, ActionRequirement, EffectTarget, HitDef, Program, RandomMode, StackPolicy, StatusDef,
};
use crate::event::{
    BlockReason, CommandCode, CommandOutcome, CommandResult, CommandTrigger, Diagnostic, EventKind,
    NotReachedReason, Phase, ResourceReason, ResourceScope, SimEvent, StatusChangeKind,
    StatusTarget,
};
use crate::ids::{
    ACTION_COUNT, ActionCode, CommandId, EnemyId, Frame, GearId, OperatorId, ReactionId,
    SLOT_COUNT, SlotId, StatusId,
};

pub const CONTRACT_VERSION: &str = "v0.2-sim";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimError {
    pub message: String,
}

impl SimError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SimError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotConfig {
    pub operator: Option<OperatorId>,
    pub gears: Vec<GearId>,
    pub initial_energy: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimCommandKind {
    Action { slot: SlotId, action: ActionCode },
    Switch { target: SlotId },
}

impl SimCommandKind {
    fn code(self) -> CommandCode {
        match self {
            SimCommandKind::Action { action, .. } => CommandCode::Action(action),
            SimCommandKind::Switch { .. } => CommandCode::Switch,
        }
    }

    fn command_slot(self) -> Option<SlotId> {
        match self {
            SimCommandKind::Action { slot, .. } => Some(slot),
            SimCommandKind::Switch { .. } => None,
        }
    }

    fn target_slot(self) -> Option<SlotId> {
        match self {
            SimCommandKind::Switch { target } => Some(target),
            SimCommandKind::Action { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimCommand {
    pub id: String,
    pub kind: SimCommandKind,
    pub trigger: CommandTrigger,
}

#[derive(Clone, Debug)]
pub struct SimInput<'a> {
    pub program: &'a Program,
    pub slots: [SlotConfig; SLOT_COUNT],
    pub main: SlotId,
    pub enemy: EnemyId,
    pub enemy_label: String,
    pub initial_sp: i64,
    pub commands: Vec<SimCommand>,
    pub end_frame: Frame,
    pub random: RandomMode,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StatusSnapshot {
    pub status: StatusId,
    pub stacks: u32,
    pub expires_at: Frame,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionSnapshot {
    pub code: ActionCode,
    pub segment: usize,
    pub segment_started: bool,
    pub action_end: Frame,
    pub segment_end: Frame,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActorSnapshot {
    pub remaining: Vec<(String, u32)>,
    pub occupied: bool,
    pub energy: f64,
    pub action: Option<ActionSnapshot>,
    pub statuses: Vec<StatusSnapshot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnemySnapshot {
    pub hp: f64,
    pub poise: f64,
    pub broken: bool,
    pub statuses: Vec<StatusSnapshot>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameSnapshot {
    pub frame: Frame,
    pub main: SlotId,
    pub sp: i64,
    pub sp_lost: u64,
    pub energy_lost: [f64; SLOT_COUNT],
    pub actors: [ActorSnapshot; SLOT_COUNT],
    pub enemy: EnemySnapshot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WaitSpan {
    pub start: Frame,
    pub until: Frame,
    pub first: BlockReason,
    pub last: BlockReason,
}
#[derive(Clone, Debug, PartialEq)]
pub struct SimResult {
    pub waits: Vec<Vec<WaitSpan>>,
    pub pack_id: String,
    pub contract_version: &'static str,
    pub fps: u32,
    pub end_frame: Frame,
    pub enemy_label: String,
    pub random: RandomMode,
    pub events: Vec<SimEvent>,
    pub snapshots: Vec<FrameSnapshot>,
    pub commands: Vec<CommandResult>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Runs the deterministic v1 Simulation Contract. The function is pure: it
/// performs no I/O and reads no ambient state.
pub fn run(input: &SimInput<'_>) -> Result<SimResult, SimError> {
    run_with_snapshots(input, |_| true)
}

/// Simulate the entire axis, retaining only selected frame-end snapshots.
/// Events and command outcomes are always complete. For sparse results use
/// FrameSnapshot.frame, not the vector index, to identify a frame.
pub fn run_with_snapshots(
    input: &SimInput<'_>,
    keep: impl Fn(Frame) -> bool,
) -> Result<SimResult, SimError> {
    Simulation::new(input)?.run(keep)
}

/// Release each command no earlier than its round boundary, keeping one world.
pub fn run_scheduled(
    input: &SimInput<'_>,
    releases: Vec<Frame>,
    keep: impl Fn(Frame) -> bool,
) -> Result<SimResult, SimError> {
    if releases.len() != input.commands.len() {
        return Err(SimError::new("invalid release count"));
    }
    let mut sim = Simulation::new(input)?;
    sim.releases = releases;
    sim.run(keep)
}

fn validate_input(input: &SimInput<'_>) -> Result<(), SimError> {
    input.program.validate_structure().map_err(SimError::new)?;

    if input.initial_sp < 0 {
        return Err(SimError::new("initial sp must be non-negative"));
    }
    if let Some(max) = input.program.team_sp_max {
        if input.initial_sp > max {
            return Err(SimError::new(format!(
                "initial sp {} exceeds pack team_sp_max {}",
                input.initial_sp, max
            )));
        }
    }
    let main_index = input
        .main
        .index()
        .ok_or_else(|| SimError::new(format!("invalid main slot {}", input.main)))?;
    if input.slots[main_index].operator.is_none() {
        return Err(SimError::new(format!(
            "main slot {} is not occupied",
            input.main
        )));
    }
    if input.enemy.0 >= input.program.enemies.len() {
        return Err(SimError::new("enemy reference is out of range"));
    }
    for (index, slot) in input.slots.iter().enumerate() {
        if let Some(operator) = slot.operator {
            if operator.0 >= input.program.operators.len() {
                return Err(SimError::new(format!(
                    "slot {} operator reference is out of range",
                    SlotId(index as u8)
                )));
            }
        }
        for gear in &slot.gears {
            if gear.0 >= input.program.gear.len() {
                return Err(SimError::new(format!(
                    "slot {} gear reference is out of range",
                    SlotId(index as u8)
                )));
            }
        }
        if slot.initial_energy < 0 {
            return Err(SimError::new(format!(
                "slot {} initial energy must be non-negative",
                SlotId(index as u8)
            )));
        }
        if let Some(operator_id) = slot.operator {
            if let Some(operator) = input.program.operator(operator_id) {
                if let Some(max) = operator.energy_max {
                    if slot.initial_energy as f64 > max {
                        return Err(SimError::new(format!(
                            "slot {} initial energy {} exceeds operator energy_max {}",
                            SlotId(index as u8),
                            slot.initial_energy,
                            max
                        )));
                    }
                }
            }
        }
    }

    let mut command_ids = BTreeSet::new();
    for command in &input.commands {
        if !command_ids.insert(command.id.as_str()) {
            return Err(SimError::new(format!(
                "duplicate command id {}",
                command.id
            )));
        }
        match command.kind {
            SimCommandKind::Action { slot, action } => {
                let index = slot
                    .index()
                    .ok_or_else(|| SimError::new(format!("invalid slot {}", slot)))?;
                let Some(operator) = input.slots[index].operator else {
                    return Err(SimError::new(format!(
                        "command {} references empty slot {}",
                        command.id, slot
                    )));
                };
                let Some(operator_def) = input.program.operator(operator) else {
                    return Err(SimError::new("operator reference is out of range"));
                };
                if operator_def.action(action).is_none() {
                    return Err(SimError::new(format!(
                        "command {} requests action {} for slot {}, which has no definition",
                        command.id, action, slot
                    )));
                }
            }
            SimCommandKind::Switch { target } => {
                let index = target
                    .index()
                    .ok_or_else(|| SimError::new(format!("invalid slot {}", target)))?;
                if input.slots[index].operator.is_none() {
                    return Err(SimError::new(format!(
                        "switch command {} targets empty slot {}",
                        command.id, target
                    )));
                }
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct ActiveCooldown {
    ready: Frame,
    command: CommandId,
}

#[derive(Clone, Debug)]
struct ActiveAction {
    command: CommandId,
    action: ActionCode,
    segment: usize,
    segment_start: Frame,
    segment_end: Frame,
    action_end: Frame,
    segment_started_this_frame: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct StatusInstance {
    status: StatusId,
    stacks: u32,
    expires_at: Frame,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct StatusContainer {
    /// Sorted by `StatusId` so event order never depends on insertion order.
    items: Vec<StatusInstance>,
}

impl StatusContainer {
    fn snapshot(&self) -> Vec<StatusSnapshot> {
        self.items
            .iter()
            .map(|item| StatusSnapshot {
                status: item.status,
                stacks: item.stacks,
                expires_at: item.expires_at,
            })
            .collect()
    }
}

#[derive(Clone, Debug)]
struct ActorState {
    operator: Option<OperatorId>,
    gears: Vec<GearId>,
    triggers: Vec<triggers::Listener>,
    energy: f64,
    cooldowns: Vec<Option<ActiveCooldown>>,
    combo_ready_until: Vec<Option<Frame>>,
    action: Option<ActiveAction>,
    statuses: StatusContainer,
}

impl ActorState {
    fn new(config: &SlotConfig) -> Self {
        Self {
            operator: config.operator,
            gears: config.gears.clone(),
            triggers: vec![Default::default(); config.gears.len()],
            energy: config.initial_energy as f64,
            cooldowns: (0..ACTION_COUNT).map(|_| None).collect(),
            combo_ready_until: (0..ACTION_COUNT).map(|_| None).collect(),
            action: None,
            statuses: StatusContainer::default(),
        }
    }

    fn occupied(&self) -> bool {
        self.operator.is_some()
    }
}

#[derive(Clone, Debug)]
struct EnemyState {
    hp: f64,
    poise: f64,
    broken: bool,
    statuses: StatusContainer,
}

struct SimState {
    sp_lost: u64,
    energy_lost: [f64; SLOT_COUNT],
    sp: i64,
    main: SlotId,
    actors: [ActorState; SLOT_COUNT],
    enemy: EnemyState,
}

struct EventSink {
    events: Vec<SimEvent>,
    next_seq: u32,
}

impl EventSink {
    fn new() -> Self {
        Self {
            events: Vec::new(),
            next_seq: 0,
        }
    }

    fn emit(&mut self, frame: Frame, phase: Phase, kind: EventKind) {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.events.push(SimEvent {
            frame,
            seq,
            phase,
            kind,
        });
    }
}

/// Small deterministic PRNG used only by the seeded random mode.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

struct Simulation<'a> {
    input: &'a SimInput<'a>,
    program: &'a Program,
    state: SimState,
    queues: [VecDeque<CommandId>; SLOT_COUNT],
    switch_queue: VecDeque<CommandId>,
    outcomes: Vec<Option<CommandOutcome>>,
    last_reason: Vec<Option<BlockReason>>,
    waits: Vec<Vec<WaitSpan>>,
    releases: Vec<Frame>,
    sink: EventSink,
    snapshots: Vec<FrameSnapshot>,
    rng: SplitMix64,
}

impl<'a> Simulation<'a> {
    fn new(input: &'a SimInput<'a>) -> Result<Self, SimError> {
        validate_input(input)?;

        let actors = std::array::from_fn(|index| ActorState::new(&input.slots[index]));
        let enemy_def = input
            .program
            .enemy(input.enemy)
            .ok_or_else(|| SimError::new("enemy reference is out of range"))?;
        let state = SimState {
            sp_lost: 0,
            energy_lost: [0.; SLOT_COUNT],
            sp: input.initial_sp,
            main: input.main,
            actors,
            enemy: EnemyState {
                hp: enemy_def.hp,
                poise: enemy_def.poise,
                broken: enemy_def.poise <= 0.0,
                statuses: StatusContainer::default(),
            },
        };

        let mut queues = std::array::from_fn(|_| VecDeque::new());
        let mut switch_queue = VecDeque::new();
        for (index, command) in input.commands.iter().enumerate() {
            let id = CommandId(index);
            match command.kind {
                SimCommandKind::Action { slot, .. } => {
                    let slot_index = slot
                        .index()
                        .ok_or_else(|| SimError::new(format!("invalid slot {}", slot)))?;
                    queues[slot_index].push_back(id);
                }
                SimCommandKind::Switch { .. } => switch_queue.push_back(id),
            }
        }

        let command_count = input.commands.len();
        let rng = match input.random {
            RandomMode::Seeded(seed) => SplitMix64::new(seed),
            RandomMode::Expected => SplitMix64::new(0),
        };

        Ok(Self {
            input,
            program: input.program,
            state,
            queues,
            switch_queue,
            outcomes: (0..command_count).map(|_| None).collect(),
            waits: vec![Vec::new(); command_count],
            releases: Vec::new(),
            last_reason: (0..command_count).map(|_| None).collect(),
            sink: EventSink::new(),
            snapshots: Vec::new(),
            rng,
        })
    }

    fn run(mut self, keep: impl Fn(Frame) -> bool) -> Result<SimResult, SimError> {
        for offset in 0..self.input.end_frame.0 {
            let frame = Frame(offset);
            self.phase_clock(frame);
            self.phase_boundary(frame);
            self.phase_input(frame)?;
            self.phase_resolution(frame)?;

            if keep(frame) {
                self.snapshots.push(self.make_snapshot(frame));
            }
            for actor in &mut self.state.actors {
                if let Some(action) = actor.action.as_mut() {
                    action.segment_started_this_frame = false;
                }
            }
        }

        self.finalize_outcomes();
        let commands = self.build_command_results();
        let result = SimResult {
            pack_id: self.program.pack_id.clone(),
            contract_version: CONTRACT_VERSION,
            fps: self.program.fps,
            end_frame: self.input.end_frame,
            enemy_label: self.input.enemy_label.clone(),
            random: self.input.random,
            events: self.sink.events,
            snapshots: self.snapshots,
            waits: self.waits,
            commands,
            diagnostics: Vec::new(),
        };
        Ok(result)
    }

    fn cooldown_end(&self, frame: Frame, duration: u32) -> Result<Frame, SimError> {
        crate::timeline::deadline(&self.program.timeline, frame.0, duration, |i| {
            i.cooldown_percent
        })
        .map(Frame)
        .ok_or_else(|| SimError::new("cooldown exceeds frame range"))
    }
    fn phase_clock(&mut self, frame: Frame) {
        for index in 0..SLOT_COUNT {
            let slot = SlotId(index as u8);
            for code in ActionCode::ALL {
                let ready = self.state.actors[index].cooldowns[code.index()]
                    .as_ref()
                    .map(|cooldown| (cooldown.ready, cooldown.command));
                if let Some((ready, command)) = ready {
                    if ready <= frame {
                        self.state.actors[index].cooldowns[code.index()] = None;
                        self.sink.emit(
                            frame,
                            Phase::Clock,
                            EventKind::CooldownReady {
                                slot,
                                action: code,
                                command,
                            },
                        );
                    }
                }
            }
        }

        for index in 0..SLOT_COUNT {
            let slot = SlotId(index as u8);
            let container = &mut self.state.actors[index].statuses;
            expire_statuses(container, StatusTarget::Actor(slot), frame, &mut self.sink);
        }
        expire_statuses(
            &mut self.state.enemy.statuses,
            StatusTarget::Enemy,
            frame,
            &mut self.sink,
        );
    }

    fn phase_boundary(&mut self, frame: Frame) {
        if let Some(regen) = self.program.team_sp_regen {
            if frame.0 > 0 && frame.0.is_multiple_of(regen.every_frames) {
                let before = self.state.sp;
                let max = self.program.team_sp_max.unwrap_or(i64::MAX);
                let after = before.saturating_add(regen.amount).min(max);
                self.state.sp_lost = self
                    .state
                    .sp_lost
                    .saturating_add(regen.amount.saturating_sub(after - before).max(0) as u64);
                if after != before {
                    self.state.sp = after;
                    self.sink.emit(
                        frame,
                        Phase::Boundary,
                        EventKind::ResourceChanged {
                            scope: ResourceScope::TeamSp,
                            before: before as f64,
                            after: after as f64,
                            reason: ResourceReason::SpRegen,
                            source_command: None,
                        },
                    );
                }
            }
        }

        enum Boundary {
            Segment {
                command: CommandId,
                slot: SlotId,
                action: ActionCode,
                segment: usize,
                segment_end: Frame,
            },
            End {
                command: CommandId,
                slot: SlotId,
                action: ActionCode,
            },
        }

        for index in 0..SLOT_COUNT {
            let operator = self.state.actors[index].operator;
            let Some(operator) = operator else {
                continue;
            };
            let slot = SlotId(index as u8);
            let change = {
                let actor = &mut self.state.actors[index];
                let Some(active) = actor.action.as_mut() else {
                    continue;
                };
                if frame < active.segment_end {
                    continue;
                }
                let def = self
                    .program
                    .operator(operator)
                    .and_then(|operator| operator.action(active.action))
                    .expect("validated action definition");
                if active.segment + 1 < def.segments.len() {
                    let segment = active.segment + 1;
                    let segment_start = frame;
                    let segment_end = frame + def.segments[segment].duration;
                    active.segment = segment;
                    active.segment_start = segment_start;
                    active.segment_end = segment_end;
                    active.segment_started_this_frame = true;
                    Boundary::Segment {
                        command: active.command,
                        slot,
                        action: active.action,
                        segment,
                        segment_end,
                    }
                } else {
                    Boundary::End {
                        command: active.command,
                        slot,
                        action: active.action,
                    }
                }
            };

            match change {
                Boundary::Segment {
                    command,
                    slot,
                    action,
                    segment,
                    segment_end,
                } => {
                    self.sink.emit(
                        frame,
                        Phase::Boundary,
                        EventKind::SegmentStarted {
                            command,
                            slot,
                            action,
                            segment,
                            segment_end,
                        },
                    );
                }
                Boundary::End {
                    command,
                    slot,
                    action,
                } => {
                    self.state.actors[index].action = None;
                    self.sink.emit(
                        frame,
                        Phase::Boundary,
                        EventKind::ActionEnded {
                            command,
                            slot,
                            action,
                        },
                    );
                }
            }
        }
    }

    fn make_snapshot(&self, frame: Frame) -> FrameSnapshot {
        let actors = std::array::from_fn(|index| {
            let actor = &self.state.actors[index];
            let mut remaining = Vec::new();
            if !self.releases.is_empty() {
                let end = frame.0 + 1;
                for code in ActionCode::ALL {
                    if let Some(cd) = &actor.cooldowns[code.index()] {
                        if cd.ready.0 > end {
                            remaining.push((format!("cd-{code}"), cd.ready.0 - end));
                        }
                    }
                    if let Some(until) = actor.combo_ready_until[code.index()] {
                        if until.0 > end {
                            remaining.push((format!("window-{code}"), until.0 - end));
                        }
                    }
                }
                for (gear, state) in actor.gears.iter().zip(&actor.triggers) {
                    if state.ready.0 > end {
                        remaining.push((
                            format!("gear-{}", self.program.gear(*gear).unwrap().id),
                            state.ready.0 - end,
                        ));
                    }
                }
            }
            ActorSnapshot {
                remaining,
                occupied: actor.occupied(),
                energy: actor.energy,
                action: actor.action.as_ref().map(|active| ActionSnapshot {
                    code: active.action,
                    segment: active.segment,
                    segment_started: active.segment_started_this_frame,
                    action_end: active.action_end,
                    segment_end: active.segment_end,
                }),
                statuses: actor.statuses.snapshot(),
            }
        });
        FrameSnapshot {
            frame,
            main: self.state.main,
            sp: self.state.sp,
            sp_lost: self.state.sp_lost,
            energy_lost: self.state.energy_lost,
            actors,
            enemy: EnemySnapshot {
                hp: self.state.enemy.hp,
                poise: self.state.enemy.poise,
                broken: self.state.enemy.broken,
                statuses: self.state.enemy.statuses.snapshot(),
            },
        }
    }
}
