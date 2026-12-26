use super::{Checks, Observation, Round, tolerance::Scan};
use crate::lab::{
    analyze, build_input, common::outcome_label, experiments, prepare_axis, run_simulation,
};
use crate::{Cli, Failure};
use serde_json::json;
use std::{collections::HashSet, path::Path};
use xaihi_lab::{
    CommandCode, CommandOutcome, CommandTrigger, EventKind, Frame, RandomMode, SimInput,
};

pub(super) fn simulate(cli: &Cli, path: &Path, cycles: u32) -> Result<Observation, Failure> {
    let (program, axis) = prepare_axis(cli, path)?;
    observe(build_input(&program, axis, RandomMode::Expected), cycles)
}

fn observe(mut input: SimInput<'_>, cycles: u32) -> Result<Observation, Failure> {
    let program = input.program;
    let period = input.end_frame.0;
    let size = input.commands.len();
    if size == 0 || period == 0 {
        return Err(Failure::input("review requires a nonempty rotation"));
    }
    let result = if cycles == 1 {
        run_simulation(&input, |f| f.0 + 1 == period)?
    } else {
        experiments::run_cycles(&mut input, cycles, None)?.result
    };

    let mut depleted = program.enemy(input.enemy).filter(|e| e.hp <= 0.).map(|_| 0);
    let mut hits = vec![false; result.commands.len()];
    for event in &result.events {
        if let EventKind::Hit {
            command, hp_after, ..
        } = event.kind
        {
            if hp_after <= 0. {
                depleted.get_or_insert(event.frame.0);
            }
            hits[command.0] = true;
        }
    }
    let mut combos = vec![0; cycles as usize];
    for id in analyze::consumed_ids(&input, &result) {
        combos[id / size] += 1;
    }
    let mut sp = input.initial_sp as f64;
    let mut problems = Vec::new();
    if let Some(frame) = depleted {
        problems.push(json!({"event":"TargetHpDepleted","frame":frame,"round":frame / period + 1}));
    }
    let mut rounds = Vec::new();
    for (i, commands) in result.commands.chunks_exact(size).enumerate() {
        let round = i as u32 + 1;
        let end = Frame(round * period);
        let mut started = 0;
        for cmd in commands {
            let (event, frame) = match cmd.outcome {
                CommandOutcome::Accepted { .. } => {
                    started += 1;
                    if experiments::finished(&cmd.outcome, end) {
                        continue;
                    }
                    ("CrossedBoundary", Some(end.0))
                }
                CommandOutcome::Rejected { frame, .. } => ("Rejected", Some(frame.0)),
                CommandOutcome::NeverReady { .. } => ("NeverReady", None),
                CommandOutcome::NotReached { .. } => ("NotReached", None),
            };
            problems.push(
                json!({"event":event,"frame":frame,"round":round,"id":cmd.id,
                "reason":outcome_label(&result, &cmd.outcome)}),
            );
        }
        let opening_sp = sp;
        sp = result.snapshots[i].sp as f64;
        rounds.push(Round {
            round,
            planned: size,
            started,
            combos: combos[i],
            damage_casts: hits[i * size..(i + 1) * size]
                .iter()
                .filter(|h| **h)
                .count(),
            switches: Some(
                commands
                    .iter()
                    .filter(|c| c.code == CommandCode::Switch)
                    .count(),
            ),
            opening_sp,
            closing_sp: sp,
        });
    }
    Ok(Observation {
        origin: json!({"backend":"native","scope":"rule-lab","targetCheck":"dummy-hp","mode":"expected","pack":program.pack_id,
            "contract":result.contract_version,"provenance":program.provenance}),
        fps: result.fps,
        period,
        rounds,
        final_sp: sp,
        problems,
    })
}

pub(super) fn scan(
    cli: &Cli,
    axis: &Path,
    steps: &[String],
    radius: u16,
    cycles: u32,
    checks: &Checks,
) -> Result<serde_json::Value, Failure> {
    let (program, axis) = prepare_axis(cli, axis)?;
    let trials = 1 + 2 * usize::from(radius) * steps.len();
    if !axis.explicit_ids
        || radius == 0
        || trials > 4096
        || steps.iter().collect::<HashSet<_>>().len() != steps.len()
    {
        return Err(Failure::input(
            "use explicit IDs, distinct steps, a positive radius and at most 4096 trials",
        ));
    }
    let input = build_input(&program, axis, RandomMode::Expected);
    experiments::budget(
        input.end_frame.0,
        input.commands.len(),
        cycles.saturating_pow(2) * trials as u32,
    )?;
    let base = observe(input.clone(), cycles)?;
    let mut scan = Scan::new(&base, radius, checks);
    for id in steps {
        let Some((i, cmd)) = input.commands.iter().enumerate().find(|(_, c)| c.id == *id) else {
            return Err(Failure::input(format!("unknown command {id}")));
        };
        let CommandTrigger::At(Frame(from)) = cmd.trigger else {
            return Err(Failure::input(format!("{id} requires an at= frame")));
        };
        if !scan.valid() {
            continue;
        }
        scan.step(id, from, None, |delta| {
            let Some(to) = from.checked_add_signed(delta) else {
                return Ok(None);
            };
            let interval = from.min(to)..=from.max(to);
            if to >= input.end_frame.0 || input.commands.iter().enumerate().any(|(j, c)| {
                j != i && matches!(c.trigger, CommandTrigger::At(Frame(t)) if interval.contains(&t))
            }) {
                return Ok(None);
            }
            let mut trial = input.clone();
            trial.commands[i].trigger = CommandTrigger::At(Frame(to));
            observe(trial, cycles).map(Some)
        })?;
    }
    Ok(scan.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn finite_target_cannot_validate_a_longer_loop() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
        let cli = Cli::try_parse_from([
            "xaihi",
            "--pack-dir",
            root.join("packs").to_str().unwrap(),
            "guide",
        ])
        .unwrap();
        let (mut program, axis) = prepare_axis(&cli, &root.join("axis/chain-ok.xai")).unwrap();
        program.enemies[0].hp = 1.;
        let observation = observe(build_input(&program, axis, RandomMode::Expected), 3).unwrap();
        assert_eq!(observation.problems[0]["event"], "TargetHpDepleted");
        assert_eq!(observation.problems[0]["frame"], 4);
        assert_eq!(observation.origin["scope"], "rule-lab");
    }
}
