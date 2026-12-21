use crate::ids::{ActionCode, CommandId, Frame, ReactionId, SlotId, StatusId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Clock,
    Boundary,
    Input,
    Resolution,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Clock => "clock",
            Phase::Boundary => "boundary",
            Phase::Input => "input",
            Phase::Resolution => "resolution",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandTrigger {
    At(Frame),
    WhenReady,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandCode {
    Action(ActionCode),
    Switch,
}

impl CommandCode {
    pub fn as_str(self) -> &'static str {
        match self {
            CommandCode::Action(ActionCode::M) => "M",
            CommandCode::Action(ActionCode::H) => "H",
            CommandCode::Action(ActionCode::P) => "P",
            CommandCode::Action(ActionCode::F) => "F",
            CommandCode::Action(ActionCode::D) => "D",
            CommandCode::Action(ActionCode::C) => "C",
            CommandCode::Action(ActionCode::E) => "E",
            CommandCode::Action(ActionCode::U) => "U",
            CommandCode::Switch => "X",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BlockReason {
    InputLocked { until: Frame },
    NotMain { main: SlotId },
    ActorBusy { action: ActionCode, until: Frame },
    OnCooldown { action: ActionCode, ready_at: Frame },
    ComboNotReady { action: ActionCode },
    InsufficientSp { need: i64, have: i64 },
    InsufficientEnergy { need: f64, have: f64 },
    ActionUnavailable { slot: SlotId, action: ActionCode },
    InvalidTarget { target: SlotId },
    AtMissed { scheduled: Frame, now: Frame },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotReachedReason {
    BlockedByQueue { blocker: CommandId },
    AtAfterEnd { scheduled: Frame, end: Frame },
    NotEvaluated,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandOutcome {
    Accepted {
        frame: Frame,
        /// Exclusive end frame for actions; `None` for a team-level switch.
        action_end: Option<Frame>,
    },
    Rejected {
        frame: Frame,
        reason: BlockReason,
    },
    NeverReady {
        last_reason: Option<BlockReason>,
    },
    NotReached {
        reason: NotReachedReason,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommandResult {
    pub id: String,
    pub code: CommandCode,
    /// Actor slot for action commands; `None` for switch commands.
    pub slot: Option<SlotId>,
    /// Target slot for switch commands; `None` for action commands.
    pub target: Option<SlotId>,
    pub trigger: CommandTrigger,
    pub outcome: CommandOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusTarget {
    Actor(SlotId),
    Enemy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusChangeKind {
    Applied,
    Refreshed,
    Stacked,
    Consumed,
    Expired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceScope {
    TeamSp,
    ActorEnergy(SlotId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceReason {
    ActionCost(ActionCode),
    HitGain(ActionCode),
    SpRegen,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EventKind {
    CommandAccepted {
        command: CommandId,
        code: CommandCode,
        slot: Option<SlotId>,
        target: Option<SlotId>,
    },
    CommandRejected {
        command: CommandId,
        code: CommandCode,
        slot: Option<SlotId>,
        target: Option<SlotId>,
        reason: BlockReason,
    },
    MainChanged {
        from: SlotId,
        to: SlotId,
        command: CommandId,
    },
    ActionStarted {
        command: CommandId,
        slot: SlotId,
        action: ActionCode,
        segment: usize,
        action_end: Frame,
        segment_end: Frame,
    },
    SegmentStarted {
        command: CommandId,
        slot: SlotId,
        action: ActionCode,
        segment: usize,
        segment_end: Frame,
    },
    ActionEnded {
        command: CommandId,
        slot: SlotId,
        action: ActionCode,
    },
    Hit {
        attack: f64,
        coeff: f64,
        factor: f64,
        modifiers: Vec<(StatusId, u32)>,
        command: CommandId,
        slot: SlotId,
        action: ActionCode,
        segment: usize,
        damage: f64,
        poise_damage: f64,
        crit: Option<bool>,
        hp_after: f64,
        poise_after: f64,
    },
    ResourceChanged {
        scope: ResourceScope,
        before: f64,
        after: f64,
        reason: ResourceReason,
        source_command: Option<CommandId>,
    },
    CooldownStarted {
        slot: SlotId,
        action: ActionCode,
        base_frames: u32,
        delta_frames: i32,
        ready_frame: Frame,
        command: CommandId,
    },
    CooldownReady {
        slot: SlotId,
        action: ActionCode,
        command: CommandId,
    },
    ComboWindowOpened {
        slot: SlotId,
        action: ActionCode,
        until: Frame,
        source_command: CommandId,
    },
    StatusChanged {
        source_gear: Option<crate::ids::GearId>,
        target: StatusTarget,
        status: StatusId,
        kind: StatusChangeKind,
        stacks_before: u32,
        stacks_after: u32,
        expires_at: Option<Frame>,
        source_command: Option<CommandId>,
    },
    ReactionTriggered {
        target: StatusTarget,
        reaction: ReactionId,
        tag: String,
        consumed: u32,
        result_status: StatusId,
        result_stacks: u32,
        source_command: Option<CommandId>,
    },
    EnemyBroken {
        source_command: Option<CommandId>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SimEvent {
    pub frame: Frame,
    /// Global monotonic event sequence across the simulation.
    pub seq: u32,
    pub phase: Phase,
    pub kind: EventKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub command: Option<CommandId>,
    pub frame: Option<Frame>,
}
