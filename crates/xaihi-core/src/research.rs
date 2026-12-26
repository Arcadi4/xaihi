//! Experiments on observed battles. Independent of the native simulator, the
//! input file format and the external engine. Each producer validates execution.
use std::collections::BTreeMap;

pub mod tolerance;

pub const SP_EPSILON: f64 = 1e-6;

#[derive(Default)]
pub struct Requirements {
    pub min_combos: Option<u64>,
    pub max_switches: Option<usize>,
    pub max_inputs: Option<usize>,
}

/// Only facts used by the checks. A missing count must not be treated as zero.
pub struct Round {
    pub planned: usize,
    pub combos: u64,
    pub switches: Option<usize>,
    pub closing_sp: f64,
}

pub struct Findings {
    pub failed_rounds: BTreeMap<&'static str, Vec<u32>>,
    pub sp_delta: f64,
    pub last_delta: Option<f64>,
}

impl Findings {
    pub fn declining(&self) -> bool {
        self.sp_delta < -SP_EPSILON || self.last_delta.is_some_and(|d| d < -SP_EPSILON)
    }
}

impl Requirements {
    pub fn check(&self, planned: usize, combos: u64, switches: Option<usize>) -> Vec<&'static str> {
        let mut issues = Vec::new();
        if let Some(max) = self.max_switches {
            match switches {
                None => issues.push("switch count unavailable"),
                Some(n) if n > max => issues.push("switch count"),
                _ => {}
            }
        }
        if self.max_inputs.is_some_and(|limit| planned > limit) {
            issues.push("input count");
        }
        if self.min_combos.is_some_and(|n| combos < n) {
            issues.push("insufficient combos");
        }
        issues
    }

    /// The last round boundary may precede the final resource tick.
    pub fn assess(
        &self,
        rounds: impl IntoIterator<Item = Round>,
        initial_sp: f64,
        final_sp: f64,
    ) -> Findings {
        let mut failed_rounds = BTreeMap::<_, Vec<_>>::new();
        let mut previous = None;
        let mut last_delta = None;
        for (number, r) in (1u32..).zip(rounds) {
            for reason in self.check(r.planned, r.combos, r.switches) {
                failed_rounds.entry(reason).or_default().push(number);
            }
            last_delta = previous.map(|sp| r.closing_sp - sp);
            previous = Some(r.closing_sp);
        }
        Findings {
            failed_rounds,
            sp_delta: final_sp - initial_sp,
            last_delta,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn positive_total_does_not_hide_last_round_loss_or_missing_observations() {
        let limits = Requirements {
            max_switches: Some(0),
            ..Default::default()
        };
        let round = |closing_sp, switches| Round {
            planned: 3,
            combos: 1,
            switches,
            closing_sp,
        };
        let findings = limits.assess([round(110., Some(0)), round(105., None)], 100., 106.);
        assert_eq!(findings.failed_rounds["switch count unavailable"], [2]);
        assert_eq!(findings.sp_delta, 6.);
        assert_eq!(findings.last_delta, Some(-5.));
        assert!(findings.declining());
    }
}
