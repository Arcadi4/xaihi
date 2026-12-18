use std::fmt;
use std::ops::Add;

/// An integer frame on the simulation timeline. Frame `f` covers `[f, f + 1)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Frame(pub u32);

impl Frame {
    pub const fn new(frame: u32) -> Self {
        Self(frame)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl Add<u32> for Frame {
    type Output = Frame;

    fn add(self, rhs: u32) -> Self::Output {
        Frame(self.0 + rhs)
    }
}

impl fmt::Display for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

pub const SLOT_COUNT: usize = 4;

/// A squad slot, ``A`` through ``D``.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlotId(pub u8);

impl SlotId {
    pub const ALL: [SlotId; SLOT_COUNT] = [SlotId(0), SlotId(1), SlotId(2), SlotId(3)];

    pub fn index(self) -> Option<usize> {
        (usize::from(self.0) < SLOT_COUNT).then_some(usize::from(self.0))
    }

    pub fn label(self) -> char {
        (b'A' + self.0) as char
    }

    pub fn from_letter(letter: char) -> Option<Self> {
        let upper = letter.to_ascii_uppercase();
        if ('A'..='D').contains(&upper) {
            Some(Self(upper as u8 - b'A'))
        } else {
            None
        }
    }
}

impl fmt::Display for SlotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}

macro_rules! index_id {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub usize);
    };
}

index_id!(OperatorId);
index_id!(GearId);
index_id!(EnemyId);
index_id!(ReactionId);
index_id!(StatusId);
index_id!(CommandId);

/// The eight player action codes. ``X`` (switch) is a team-level command, not
/// an action definition, and is represented separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActionCode {
    M,
    H,
    P,
    F,
    D,
    C,
    E,
    U,
}

pub const ACTION_COUNT: usize = 8;

impl ActionCode {
    pub const ALL: [ActionCode; ACTION_COUNT] = [
        ActionCode::M,
        ActionCode::H,
        ActionCode::P,
        ActionCode::F,
        ActionCode::D,
        ActionCode::C,
        ActionCode::E,
        ActionCode::U,
    ];

    pub fn index(self) -> usize {
        match self {
            ActionCode::M => 0,
            ActionCode::H => 1,
            ActionCode::P => 2,
            ActionCode::F => 3,
            ActionCode::D => 4,
            ActionCode::C => 5,
            ActionCode::E => 6,
            ActionCode::U => 7,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ActionCode::M => "M",
            ActionCode::H => "H",
            ActionCode::P => "P",
            ActionCode::F => "F",
            ActionCode::D => "D",
            ActionCode::C => "C",
            ActionCode::E => "E",
            ActionCode::U => "U",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "M" => Some(ActionCode::M),
            "H" => Some(ActionCode::H),
            "P" => Some(ActionCode::P),
            "F" => Some(ActionCode::F),
            "D" => Some(ActionCode::D),
            "C" => Some(ActionCode::C),
            "E" => Some(ActionCode::E),
            "U" => Some(ActionCode::U),
            _ => None,
        }
    }

    /// v1 main-control rule: only the current main operator may use these.
    pub fn is_main_only(self) -> bool {
        matches!(
            self,
            ActionCode::M | ActionCode::H | ActionCode::P | ActionCode::F | ActionCode::D
        )
    }
}

impl fmt::Display for ActionCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
