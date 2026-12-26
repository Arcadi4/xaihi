//! Single-input intervals and joint samples share the same battle review.
#[cfg(feature = "lab")]
use super::native;
use super::{Checks, Observation, endaxis};
use crate::{Cli, Failure};
use serde_json::{Value, json};
use std::path::PathBuf;
use xaihi_core::research::tolerance::measure;

#[derive(clap::Args)]
pub(crate) struct Options {
    #[command(subcommand)]
    source: Source,
}

#[derive(clap::Subcommand)]
enum Source {
    #[cfg(feature = "lab")]
    /// Replay each offset of the selected at= commands in the native simulator
    Native {
        #[arg(long)]
        axis: PathBuf,
        #[arg(long, value_delimiter = ',', required = true)]
        steps: Vec<String>,
        /// Frames on each side of the current input
        #[arg(long)]
        radius: u16,
        #[arg(long, default_value_t=1, value_parser=clap::value_parser!(u32).range(1..=100))]
        cycles: u32,
        #[command(flatten)]
        checks: Checks,
    },
    /// Analyze single-input or joint offset samples offline, without loading Endaxis
    Endaxis {
        /// Output of loop.mjs --steps ... with --radius or --grid, or - for stdin
        #[arg(long)]
        report: PathBuf,
        #[command(flatten)]
        checks: Checks,
    },
}

pub(super) struct Scan<'a> {
    radius: u16,
    checks: &'a Checks,
    baseline: Value,
    steps: Vec<Value>,
    closest: i32,
    limiting: Vec<String>,
}

impl<'a> Scan<'a> {
    pub(super) fn new(base: &Observation, radius: u16, checks: &'a Checks) -> Self {
        Self {
            radius,
            checks,
            baseline: base.review(checks),
            steps: vec![],
            closest: radius.into(),
            limiting: vec![],
        }
    }

    pub(super) fn valid(&self) -> bool {
        self.baseline["ok"] == true
    }

    pub(super) fn step(
        &mut self,
        id: &str,
        frame: u32,
        input: Option<Value>,
        mut probe: impl FnMut(i32) -> Result<Option<Observation>, Failure>,
    ) -> Result<(), Failure> {
        let window = measure(self.radius, |delta| {
            let Some(trial) = probe(delta)? else {
                return Ok::<_, Failure>(Some(json!({"delta":delta,"event":"ScheduleBoundary"})));
            };
            let r = trial.assess(self.checks);
            Ok((!r.passed())
                .then(|| json!({"delta":delta,"firstProblem":r.first,"violations":r.violations})))
        })?;
        let symmetric = window.early.min(window.late);
        if symmetric < self.closest {
            self.closest = symmetric;
            self.limiting.clear();
        }
        if symmetric == self.closest && symmetric < i32::from(self.radius) {
            self.limiting.push(id.to_owned());
        }
        self.steps.push(json!({
            "id":id, "frame":frame, "input":input, "early":window.early, "late":window.late,
            "passingOffsets":window.passing,
            "earlyFailure":window.first_early_failure, "lateFailure":window.first_late_failure,
        }));
        Ok(())
    }

    pub(super) fn finish(self) -> Value {
        let valid = self.valid();
        json!({
            "schema":"xaihi.tolerance.v1", "baseline":self.baseline,
            "ok":valid && self.limiting.is_empty(), "radius":self.radius, "steps":self.steps,
            "testedMargin":valid.then_some(self.closest), "limitingSteps":self.limiting,
        })
    }
}

pub(crate) fn run(_cli: &Cli, options: &Options) -> Result<(), Failure> {
    let (result, checks) = match &options.source {
        #[cfg(feature = "lab")]
        Source::Native {
            axis,
            steps,
            radius,
            cycles,
            checks,
        } => (
            native::scan(_cli, axis, steps, *radius, *cycles, checks)?,
            checks,
        ),
        Source::Endaxis { report, checks } => (endaxis::scan(report, checks)?, checks),
    };
    checks.print(result);
    Ok(())
}
