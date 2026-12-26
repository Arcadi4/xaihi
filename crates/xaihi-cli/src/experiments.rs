//! Bounded experiments. Only the simulator evaluates combat rules.
use super::{build_input, prepare_axis, run_simulation, Cli, Failure};
use crate::common::{command_with_trigger, fmt_number, outcome_label};
use std::{collections::BTreeMap, path::Path};
use xaihi_core::*;

#[derive(clap::Args)]
pub(super) struct Options {
    #[command(flatten)]
    pub limits: crate::planning::Limits,
    /// Compare complete ordered hit trace against a local reference
    #[arg(long,conflicts_with_all=["effects","cycles","timing"])]
    pub verify_hits: Option<std::path::PathBuf>,
    /// Trace applied statuses and hit-time attack modifiers
    #[arg(long, conflicts_with_all=["cycles","timing"])]
    pub effects: bool,
    /// Restrict hit coverage to one command (still reads the full event history)
    #[arg(long, requires = "effects")]
    pub focus: Option<String>,
    /// Repeat the entire axis without resetting state (2..100)
    #[arg(long, conflicts_with = "timing")]
    pub cycles: Option<u32>,
    /// First repeated command (must have at=); earlier declarations run once
    #[arg(long, requires = "cycles")]
    pub repeat_from: Option<String>,
    /// Move one at= command over an inclusive frame range
    #[arg(long,requires_all=["range","goal"])]
    pub timing: Option<String>,
    /// Inclusive FIRST..LAST, up to 4096 trials
    #[arg(long, requires = "timing")]
    range: Option<String>,
    /// Preserve exact start of COMMAND=FRAME
    #[arg(long, requires = "timing")]
    goal: Option<String>,
    /// Require all hits of the goal command to read this attack modifier
    #[arg(long, requires = "timing")]
    buff: Option<String>,
    /// Rank tested solutions by the smaller left/right margin
    #[arg(long, requires = "timing")]
    robust: bool,
    /// Require every command to be accepted and finish by end
    #[arg(long, requires = "timing")]
    complete: bool,
}

pub(super) fn finished(outcome: &CommandOutcome, end: Frame) -> bool {
    matches!(outcome,CommandOutcome::Accepted{frame,action_end} if *frame<end && action_end.is_none_or(|f|f<=end))
}

pub(super) fn budget(frames: u32, commands: usize, trials: u32) -> Result<(), Failure> {
    let work = u64::from(frames)
        .saturating_mul(commands.max(1) as u64)
        .saturating_mul(u64::from(trials));
    if frames == 0 || work > 100_000_000 {
        return Err(Failure::input(
            "experiment exceeds frame × command budget or empty period",
        ));
    }
    Ok(())
}

mod cycles;
mod diff;
mod timing;
pub(crate) mod trace;
pub(super) use cycles::{cycles, run_cycles};
pub(super) use diff::diff;
pub(super) use timing::timing;
