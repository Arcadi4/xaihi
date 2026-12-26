//! Simultaneous offsets are discrete observations, never continuous margins.
use super::{Checks, Failure, PlannedInput, baseline, invalid, trial};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Deserialize)]
pub(super) struct Grid {
    base: Value,
    steps: Vec<Step>,
    offsets: Vec<i32>,
    runs: Vec<Point>,
}

#[derive(Deserialize, Serialize)]
struct Step {
    id: String,
    frame: u32,
    input: PlannedInput,
}

#[derive(Deserialize)]
struct Point {
    deltas: Vec<i32>,
    report: Value,
}

fn check_schedule(steps: &[Step], deltas: &[i32], period: u32) -> Result<(), Failure> {
    let mut frames = Vec::new();
    for (s, &delta) in steps.iter().zip(deltas) {
        let Some(moved) = s.frame.checked_add_signed(delta).filter(|&f| f < period) else {
            return Err(invalid("joint offset outside the period"));
        };
        for &(old, new) in &frames {
            if s.frame.cmp(&old) != moved.cmp(&new) {
                return Err(invalid("joint offset changes input order"));
            }
        }
        frames.push((s.frame, moved));
    }
    Ok(())
}

impl Grid {
    pub(super) fn review(self, checks: &Checks) -> Result<Value, Failure> {
        let base = baseline(self.base)?;
        let axes = self.steps.len();
        let side = self.offsets.len();
        let points = side.checked_pow(axes as u32);
        let mut ids = HashSet::new();
        if axes < 2
            || side < 3
            || self.runs.len() >= 128
            || points != Some(self.runs.len() + 1)
            || self
                .steps
                .iter()
                .any(|s| s.id.is_empty() || !ids.insert(&s.id) || s.frame >= base.period)
            || !self.offsets.contains(&0)
            || self.offsets.windows(2).any(|p| p[0] >= p[1])
            || self
                .offsets
                .iter()
                .zip(self.offsets.iter().rev())
                .any(|(&a, &b)| a.unsigned_abs() >= base.period || a.checked_neg() != Some(b))
        {
            return Err(invalid("invalid joint offset scope or incomplete grid"));
        }
        let baseline = base.review(checks);
        let valid = baseline["ok"] == true;
        let mut seen = HashSet::new();
        let mut failed = Vec::new();
        let mut first = None;
        let mut boundaries = 0;
        for (index, Point { deltas, report }) in self.runs.into_iter().enumerate() {
            // Cardinality + unique in-range vectors prove the grid is complete.
            if deltas.len() != axes
                || deltas.iter().all(|&x| x == 0)
                || deltas.iter().any(|x| !self.offsets.contains(x))
                || !seen.insert(deltas.clone())
            {
                return Err(invalid("invalid or duplicate grid point"));
            }
            let failure = if report.is_null() {
                boundaries += 1;
                json!({"deltas":deltas,"event":"ScheduleBoundary"})
            } else {
                check_schedule(&self.steps, &deltas, base.period)?;
                let run = trial(report, &base, format!("runs[{index}] deltas={deltas:?}"))?;
                let result = run.assess(checks);
                if result.passed() {
                    continue;
                }
                json!({"deltas":deltas,"firstProblem":result.first,"violations":result.violations})
            };
            first.get_or_insert(failure);
            failed.push(deltas);
        }
        let total = seen.len() + 1;
        Ok(json!({
            "schema":"xaihi.grid-review.v1", "baseline":baseline, "steps":self.steps,
            "offsets":self.offsets, "points":total, "scheduleBoundaries":boundaries,
            "ok":valid && failed.is_empty(), "passedPoints":valid.then_some(total-failed.len()),
            "failedOffsets":valid.then_some(failed), "firstFailure":valid.then_some(first),
        }))
    }
}
