//! Backend-neutral checks on observed rounds. Combat rules belong to the producer.
mod endaxis;
mod native;

use crate::{Cli, Failure, planning::RoundLimits};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf};

const EPS: f64 = 1e-6;

#[derive(clap::Args)]
pub(crate) struct Options {
    #[command(subcommand)]
    source: Source,
}

#[derive(clap::Subcommand)]
enum Source {
    /// Run a pack-defined .xai in expected mode, preserving queues across rounds
    Native {
        #[arg(long)]
        axis: PathBuf,
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=100))]
        cycles: u32,
        #[command(flatten)]
        checks: Checks,
    },
    /// Read an existing loop report or successful search report. Never runs external code
    Endaxis {
        /// JSON report, or - for stdin (not an editable Endaxis project)
        #[arg(long)]
        report: PathBuf,
        #[command(flatten)]
        checks: Checks,
    },
}

#[derive(clap::Args)]
struct Checks {
    #[command(flatten)]
    limits: RoundLimits,
    /// Require nonnegative total SP change and, if available, last boundary change
    #[arg(long)]
    no_sp_loss: bool,
    /// Include per-round observations in the JSON
    #[arg(long)]
    rounds: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Round {
    round: u32,
    planned: usize,
    started: usize,
    combos: u64,
    damage_casts: usize,
    switches: Option<usize>,
    opening_sp: f64,
    closing_sp: f64,
}

struct Observation {
    origin: Value,
    fps: u32,
    period: u32,
    rounds: Vec<Round>,
    final_sp: f64,
    problems: Vec<Value>,
}

pub(crate) fn run(cli: &Cli, opts: &Options) -> Result<(), Failure> {
    let (observation, checks) = match &opts.source {
        Source::Native {
            axis,
            cycles,
            checks,
        } => (native::simulate(cli, axis, *cycles)?, checks),
        Source::Endaxis { report, checks } => (endaxis::read(report)?, checks),
    };
    println!("{}", observation.review(checks));
    Ok(())
}

impl Observation {
    fn review(&self, checks: &Checks) -> Value {
        let rows = &self.rounds;
        let mut by_reason = BTreeMap::<String, Vec<u32>>::new();
        for r in rows {
            for reason in checks.limits.check(r.planned, r.combos, r.switches) {
                by_reason.entry(reason).or_default().push(r.round);
            }
        }
        let mut violations: Vec<_> = by_reason
            .into_iter()
            .map(|(reason, rounds)| json!({"reason":reason,"rounds":rounds}))
            .collect();
        let delta = self.final_sp - rows[0].opening_sp;
        let last = rows
            .windows(2)
            .next_back()
            .map(|w| w[1].closing_sp - w[0].closing_sp);
        let declining = delta < -EPS || last.is_some_and(|d| d < -EPS);
        if checks.no_sp_loss && declining {
            violations.push(json!({"reason":"SP decline"}));
        }
        let first = self
            .problems
            .iter()
            .min_by_key(|p| p["frame"].as_u64().unwrap_or(u64::MAX));
        let mut result = json!({
            "schema":"xaihi.review.v1", "origin":self.origin,
            "limits":checks.limits, "noSpLoss":checks.no_sp_loss,
            "ok":first.is_none() && violations.is_empty(), "executionOk":first.is_none(),
            "fps":self.fps, "period":self.period, "cycles":rows.len(),
            "planned":rows.iter().map(|r| r.planned).sum::<usize>(),
            "started":rows.iter().map(|r| r.started).sum::<usize>(),
            "combos":rows.iter().map(|r| r.combos).sum::<u64>(),
            "damageCasts":rows.iter().map(|r| r.damage_casts).sum::<usize>(),
            "switches":rows.iter().map(|r| r.switches).sum::<Option<usize>>(),
            "spDelta":delta, "lastDelta":last, "spDecline":declining,
            "problemCount":self.problems.len(), "firstProblem":first, "violations":violations,
            "sustainability":"unproven"
        });
        if checks.rounds {
            result["rounds"] = json!(rows);
        }
        result
    }
}
