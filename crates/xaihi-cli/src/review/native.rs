use super::{Observation, Round};
use crate::{
    Cli, Failure, analyze, build_input, common::outcome_label, experiments, prepare_axis,
    run_simulation,
};
use serde_json::json;
use std::path::Path;
use xaihi_core::{CommandCode, CommandOutcome, EventKind, Frame, RandomMode};

pub(super) fn simulate(cli: &Cli, path: &Path, cycles: u32) -> Result<Observation, Failure> {
    let (program, axis) = prepare_axis(cli, path)?;
    let mut input = build_input(&program, axis, RandomMode::Expected);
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

    let mut hits = vec![false; result.commands.len()];
    for event in &result.events {
        if let EventKind::Hit { command, .. } = event.kind {
            hits[command.0] = true;
        }
    }
    let mut combos = vec![0; cycles as usize];
    for id in analyze::consumed_ids(&input, &result) {
        combos[id / size] += 1;
    }
    let mut sp = input.initial_sp as f64;
    let mut problems = Vec::new();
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
        origin: json!({"backend":"native","mode":"expected","pack":program.pack_id,
            "contract":result.contract_version,"provenance":program.provenance}),
        fps: result.fps,
        period,
        rounds,
        final_sp: sp,
        problems,
    })
}
