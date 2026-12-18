//! Resource totals from the same events used by explain. Include the initial
//! balance and every change, even when a cost and gain share a frame.
use xaihi_core::{EventKind, ResourceScope, SimInput, SLOT_COUNT};

pub(super) struct Resources {
    pub sp: Balance,
    pub energy: [Balance; SLOT_COUNT],
}

impl Resources {
    pub fn new(input: &SimInput<'_>) -> Self {
        Self {
            sp: Balance::new(input.initial_sp as f64),
            energy: std::array::from_fn(|i| Balance::new(input.slots[i].initial_energy as f64)),
        }
    }

    pub fn record(&mut self, event: &EventKind) {
        let EventKind::ResourceChanged {
            scope,
            before,
            after,
            ..
        } = event
        else {
            return;
        };
        let balance = match scope {
            ResourceScope::TeamSp => &mut self.sp,
            ResourceScope::ActorEnergy(slot) => {
                &mut self.energy[slot.index().expect("valid simulation slot")]
            }
        };
        balance.change(*before, *after);
    }
}

pub(super) struct Balance {
    pub start: f64,
    pub end: f64,
    pub min: f64,
    pub max: f64,
    pub gained: f64,
    pub spent: f64,
}

impl Balance {
    fn new(start: f64) -> Self {
        Self {
            start,
            end: start,
            min: start,
            max: start,
            gained: 0.,
            spent: 0.,
        }
    }

    fn change(&mut self, before: f64, after: f64) {
        self.end = after;
        self.min = self.min.min(after);
        self.max = self.max.max(after);
        self.gained += (after - before).max(0.);
        self.spent += (before - after).max(0.);
    }
}

#[test]
fn immediate_refund_preserves_the_low_point() {
    let mut balance = Balance::new(10.);
    balance.change(10., 0.);
    balance.change(0., 6.5);
    assert_eq!(
        (balance.start, balance.min, balance.max, balance.end),
        (10., 0., 10., 6.5)
    );
    assert_eq!((balance.spent, balance.gained), (10., 6.5));
}
