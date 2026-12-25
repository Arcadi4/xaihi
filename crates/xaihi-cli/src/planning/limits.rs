//! Shared checks for independent candidates, timing trials and continuous rounds.
use super::{Failure, Pool};
use std::{collections::BTreeSet, fmt::Write};
use xaihi_core::*;

#[derive(clap::Args, Default, PartialEq)]
pub(crate) struct Limits {
    #[command(flatten)]
    pool: Pool,
    /// Required operator IDs
    #[arg(long, value_delimiter = ',')]
    must: Vec<String>,
    /// Required action codes (comma separated, e.g. M,C,E,U)
    #[arg(long, value_delimiter = ',')]
    actions: Vec<String>,
    #[command(flatten)]
    rounds: RoundLimits,
    /// Required command IDs
    #[arg(long, value_delimiter = ',')]
    require: Vec<String>,
    /// Minimum spacing between accepted starts across all slots, in frames
    #[arg(long)]
    min_gap: Option<u32>,
    /// Latest allowed action end, exclusive boundary
    #[arg(long)]
    deadline: Option<u32>,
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
    pub(crate) fn check(
        &self,
        planned: usize,
        combos: u64,
        switches: Option<usize>,
    ) -> Vec<String> {
        let mut issues = Vec::new();
        if let Some(max) = self.max_switches {
            match switches {
                None => issues.push("switch count unavailable".into()),
                Some(n) if n > max => issues.push("switch count".into()),
                _ => {}
            }
        }
        if self.max_inputs.is_some_and(|limit| planned > limit) {
            issues.push("input count".into());
        }
        if self.min_combos.is_some_and(|n| combos < n) {
            issues.push("insufficient combos".into());
        }
        issues
    }
}

impl Limits {
    pub fn active(&self) -> bool {
        self != &Self::default()
    }
    pub fn validate(&self, p: &Program, explicit: bool) -> Result<(), Failure> {
        for code in &self.actions {
            if code != "X" && ActionCode::from_code(code).is_none() {
                return Err(Failure::input(format!("unknown action {code}")));
            }
        }
        self.pool.validate(p)?;
        for id in &self.must {
            if p.operator_index(id).is_none() {
                return Err(Failure::input(format!("unknown required operator {id}")));
            }
        }
        if !self.require.is_empty() && !explicit {
            return Err(Failure::input("--require needs explicit IDs"));
        }

        Ok(())
    }
    pub fn build(&self, input: &SimInput<'_>) -> (Vec<String>, Vec<String>) {
        let mut issues = Vec::new();
        let mut team = BTreeSet::new();
        let mut owned = self.pool.gear.clone();
        let mut build = Vec::new();
        for (i, slot) in input.slots.iter().enumerate() {
            let Some(op) = slot.operator.and_then(|id| input.program.operator(id)) else {
                continue;
            };
            if !team.insert(op.id.clone()) {
                issues.push(format!("duplicate {}", op.id));
            }
            if !self.pool.allows(&op.id) {
                issues.push(format!("outside roster {}", op.id));
            }
            let mut label = format!("{}={}", SlotId(i as u8), op.id);
            for id in &slot.gears {
                let gear = &input.program.gear(*id).unwrap().id;
                write!(label, "+{gear}").unwrap();
                if !self.pool.gear.is_empty() {
                    if let Some(pos) = owned.iter().position(|g| g == gear) {
                        owned.swap_remove(pos);
                    } else {
                        issues.push(format!("missing gear copy {gear}"));
                    }
                }
            }
            build.push(label);
        }
        for id in &self.must {
            if !team.contains(id) {
                issues.push(format!("missing operator {id}"));
            }
        }

        (build, issues)
    }
}

pub struct Check {
    pub issues: Vec<String>,
    pub last: Option<u32>,
    pub(super) switches: usize,
    pub(super) finish: u32,
    pub(super) gap: Option<u32>,
}
pub struct Round<'a> {
    pub commands: &'a [CommandResult],
    pub origin: u32,
    pub boundary: u32,
    pub suffix: String,
    pub previous: Option<u32>,
    pub used: u64,
}
impl<'a> Round<'a> {
    pub fn single(r: &'a SimResult, used: u64) -> Self {
        Self {
            commands: &r.commands,
            origin: 0,
            boundary: r.end_frame.0,
            suffix: String::new(),
            previous: None,
            used,
        }
    }
    pub fn check(self, r: &SimResult, o: &Limits) -> Check {
        let Self {
            commands,
            origin,
            boundary,
            suffix,
            previous,
            used,
        } = self;
        let mut issues = Vec::new();
        for id in &o.require {
            let required = format!("{id}{suffix}");
            if !commands.iter().any(|c| c.id == required) {
                issues.push(format!("missing command {id}"));
            }
        }
        for action in &o.actions {
            if !commands.iter().any(|c| {
                c.code.as_str() == action && matches!(c.outcome, CommandOutcome::Accepted { .. })
            }) {
                issues.push(format!("missing accepted action {action}"));
            }
        }
        let switches = commands
            .iter()
            .filter(|c| c.code == CommandCode::Switch)
            .count();
        let mut starts: Vec<_> = previous.into_iter().map(|f| (f, "previous")).collect();
        let mut finish = 0;
        for c in commands {
            if let CommandOutcome::Accepted { frame, action_end } = c.outcome {
                if frame.0 < origin {
                    issues.push(format!("{} starts before cycle", c.id));
                }
                starts.push((frame.0, c.id.as_str()));
                let end = action_end.map_or(frame.0 + 1, |f| f.0);
                finish = finish.max(end);
                if end > boundary || o.deadline.is_some_and(|d| end > origin.saturating_add(d)) {
                    issues.push(format!("{} ends {end} too late", c.id));
                }
            } else {
                issues.push(format!(
                    "{} {}",
                    c.id,
                    crate::common::outcome_label(r, &c.outcome)
                ));
            }
        }
        starts.sort_unstable();
        let closest = starts.windows(2).min_by_key(|s| s[1].0 - s[0].0);
        let gap = closest.map(|s| s[1].0 - s[0].0);
        if let (Some(pair), Some(min)) = (closest, o.min_gap) {
            if pair[1].0 - pair[0].0 < min {
                issues.push(format!("start spacing {} -> {}", pair[0].1, pair[1].1));
            }
        }
        if commands.is_empty() {
            issues.push("empty rotation".into());
        }
        issues.extend(o.rounds.check(commands.len(), used, Some(switches)));
        Check {
            issues,
            last: starts.last().map(|s| s.0),
            switches,
            finish,
            gap,
        }
    }
}
