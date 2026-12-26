//! Backend-neutral checks on observed rounds. Combat rules belong to the producer.
mod endaxis;
#[cfg(feature = "lab")]
mod native;
pub(crate) mod tolerance;

use crate::{Cli, Failure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use xaihi_core::research;

#[derive(clap::Args)]
pub(crate) struct Options {
    #[command(subcommand)]
    source: Source,
}

#[derive(clap::Subcommand)]
enum Source {
    #[cfg(feature = "lab")]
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

#[derive(clap::Args, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RoundLimits {
    /// Minimum number of consumed combo windows
    #[arg(long)]
    min_combos: Option<u64>,
    /// Maximum main switches
    #[arg(long)]
    max_switches: Option<usize>,
    /// Maximum planned inputs, including explicit switch commands
    #[arg(long)]
    max_inputs: Option<usize>,
}

impl RoundLimits {
    pub(crate) fn requirements(&self) -> research::Requirements {
        research::Requirements {
            min_combos: self.min_combos,
            max_inputs: self.max_inputs,
            max_switches: self.max_switches,
        }
    }
}

#[derive(clap::Parser)]
pub(crate) struct Checks {
    #[command(flatten)]
    limits: RoundLimits,
    /// Require nonnegative total SP change and, if available, last boundary change
    #[arg(long)]
    no_sp_loss: bool,
    /// Minimum overall SP change, independent of the last inter-round change
    #[arg(long, value_parser=finite_delta, allow_negative_numbers=true)]
    min_sp_delta: Option<f64>,
    /// Reject reports without target lifecycle or dummy HP checks
    #[arg(long)]
    require_target_check: bool,
    /// Include per-round observations in the JSON
    #[arg(long)]
    rounds: bool,
    /// Print multiline JSON for readers with a per-line limit
    #[arg(long)]
    pretty: bool,
}

fn finite_delta(text: &str) -> Result<f64, &'static str> {
    text.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or("expected a finite SP change")
}

impl Checks {
    fn print(&self, result: Value) {
        if self.pretty {
            println!("{result:#}");
        } else {
            println!("{result}");
        }
    }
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

pub(crate) fn run(_cli: &Cli, opts: &Options) -> Result<(), Failure> {
    let (observation, checks) = match &opts.source {
        #[cfg(feature = "lab")]
        Source::Native {
            axis,
            cycles,
            checks,
        } => (native::simulate(_cli, axis, *cycles)?, checks),
        Source::Endaxis { report, checks } => (endaxis::read(report)?, checks),
    };
    checks.print(observation.review(checks));
    Ok(())
}

struct Assessment<'a> {
    first: Option<&'a Value>,
    violations: Vec<Value>,
    delta: f64,
    last: Option<f64>,
    declining: bool,
}

impl Assessment<'_> {
    fn passed(&self) -> bool {
        self.first.is_none() && self.violations.is_empty()
    }
}

impl Observation {
    fn assess(&self, checks: &Checks) -> Assessment<'_> {
        let rows = &self.rounds;
        let rounds = rows.iter().map(|r| research::Round {
            planned: r.planned,
            combos: r.combos,
            switches: r.switches,
            closing_sp: r.closing_sp,
        });
        let findings =
            checks
                .limits
                .requirements()
                .assess(rounds, rows[0].opening_sp, self.final_sp);
        let declining = findings.declining();
        let mut violations: Vec<_> = findings
            .failed_rounds
            .into_iter()
            .map(|(reason, rounds)| {
                let check = match reason {
                    "switch count unavailable" | "switch count" => Some("max-switches"),
                    "input count" => Some("max-inputs"),
                    "insufficient combos" => Some("min-combos"),
                    _ => None,
                };
                json!({"reason":reason,"check":check,"rounds":rounds})
            })
            .collect();
        if self.origin["equipment"] == "incomplete" {
            violations.push(json!({"reason":"incomplete equipment","check":"equipment"}));
        }
        if checks
            .min_sp_delta
            .is_some_and(|x| findings.sp_delta + research::SP_EPSILON < x)
        {
            violations.push(json!({"reason":"SP delta below minimum","check":"min-sp-delta"}));
        }
        if checks.no_sp_loss && declining {
            violations.push(json!({"reason":"SP decline","check":"no-sp-loss"}));
        }
        if checks.require_target_check
            && !matches!(
                self.origin["targetCheck"].as_str(),
                Some("dummy-hp" | "lifecycle")
            )
        {
            violations
                .push(json!({"reason":"target check unavailable","check":"require-target-check"}));
        }
        let first = self
            .problems
            .iter()
            .min_by_key(|p| p["frame"].as_u64().unwrap_or(u64::MAX));
        Assessment {
            first,
            violations,
            delta: findings.sp_delta,
            last: findings.last_delta,
            declining,
        }
    }

    fn review(&self, checks: &Checks) -> Value {
        let rows = &self.rounds;
        let assessment = self.assess(checks);
        let mut result = json!({
            "schema":"xaihi.review.v1", "origin":self.origin,
            "limits":checks.limits, "noSpLoss":checks.no_sp_loss,
            "requireTargetCheck":checks.require_target_check,
            "ok":assessment.passed(), "executionOk":assessment.first.is_none(),
            "fps":self.fps, "period":self.period, "cycles":rows.len(),
            "durationFrames":self.period as usize * rows.len(),
            "planned":rows.iter().map(|r| r.planned).sum::<usize>(),
            "started":rows.iter().map(|r| r.started).sum::<usize>(),
            "combos":rows.iter().map(|r| r.combos).sum::<u64>(),
            "damageCasts":rows.iter().map(|r| r.damage_casts).sum::<usize>(),
            "switches":rows.iter().map(|r| r.switches).sum::<Option<usize>>(),
            "spDelta":assessment.delta, "lastDelta":assessment.last, "spDecline":assessment.declining,
            "problemCount":self.problems.len(), "firstProblem":assessment.first, "violations":assessment.violations,
            "sustainability":"unproven"
        });
        if let Some(threshold) = checks.min_sp_delta {
            result["minSpDelta"] = json!(threshold);
        }
        if checks.rounds {
            result["rounds"] = json!(rows);
        }
        result
    }
}
