//! Data-only boundary. No code, module paths or project definitions from a report are loaded.
use super::{EPS, Observation, Round};
use crate::Failure;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, BufReader},
    path::Path,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    ok: bool,
    period: u32,
    cycles: u32,
    rounds: Vec<Round>,
    initial_sp: Option<f64>,
    final_sp: f64,
    sp_delta: f64,
    min_sp: f64,
    enemy_hp: u64,
    problems: Vec<Value>,
}

fn invalid(reason: &str) -> Failure {
    Failure::input(format!("invalid Endaxis battle report: {reason}"))
}

pub(super) fn read(path: &Path) -> Result<Observation, Failure> {
    let mut raw: Value = if path == Path::new("-") {
        serde_json::from_reader(io::stdin().lock())
    } else {
        let file =
            File::open(path).map_err(|e| Failure::input(format!("{}: {e}", path.display())))?;
        serde_json::from_reader(BufReader::new(file))
    }
    .map_err(|e| invalid(&e.to_string()))?;
    let search = raw.get("winner").is_some();
    if search {
        let winner = &raw["winner"];
        if raw["ok"] != true
            || winner["ok"] != true
            || raw["cycles"] != winner["cycles"]
            || raw["attempts"]
                .as_array()
                .and_then(|a| a.last())
                .is_none_or(|last| {
                    last["period"] != winner["period"] || last.get("failure") != Some(&Value::Null)
                })
        {
            return Err(invalid("inconsistent search winner"));
        }
        raw = raw["winner"].take();
    }
    if raw.get("rounds").is_none() {
        return Err(invalid(
            "expected loop.mjs output or a successful search.mjs report",
        ));
    }
    let legacy = ["schema", "backend", "fps"]
        .iter()
        .all(|key| raw.get(key).is_none());
    if !legacy
        && (raw["schema"] != "xaihi.endaxis.loop.v1"
            || raw["backend"] != "endaxis"
            || raw["fps"] != 30)
    {
        return Err(invalid("unsupported schema, backend or frame rate"));
    }
    let r: Report = serde_json::from_value(raw).map_err(|e| invalid(&e.to_string()))?;
    let duration = u64::from(r.period) * u64::from(r.cycles);
    if !(1..=18000).contains(&duration) || r.cycles as usize != r.rounds.len() || r.enemy_hp == 0 {
        return Err(invalid("duration, target or round count"));
    }
    if r.ok != r.problems.is_empty()
        || (r.ok && (r.min_sp < -EPS || r.final_sp < -EPS))
        || (!legacy && r.initial_sp.is_none())
        || r.problems.iter().any(|p| {
            p["event"].as_str().is_none_or(str::is_empty)
                || (!p["frame"].is_null() && p["frame"].as_u64().is_none_or(|f| f > duration))
        })
    {
        return Err(invalid("inconsistent battle verdict"));
    }
    let first = &r.rounds[0];
    let mut previous = r.initial_sp.unwrap_or(first.opening_sp);
    for (i, row) in r.rounds.iter().enumerate() {
        if row.round as usize != i + 1
            || row.planned != first.planned
            || row.planned == 0
            || row.planned > r.period as usize * 4
            || row.started > row.planned
            || (r.ok && row.started != row.planned)
            || row.combos > row.started as u64
            || row.damage_casts > row.started
            || (!legacy && row.switches.is_none())
            || row.switches.is_some_and(|n| n > row.planned)
            || (previous - row.opening_sp).abs() > EPS
            || r.min_sp > row.opening_sp.min(row.closing_sp) + EPS
        {
            return Err(invalid(&format!("inconsistent round {}", i + 1)));
        }
        previous = row.closing_sp;
    }
    // Endaxis finalSp includes the end tick. The last closingSp is sampled before it.
    if (r.final_sp - first.opening_sp - r.sp_delta).abs() > EPS {
        return Err(invalid("inconsistent SP delta"));
    }
    Ok(Observation {
        origin: json!({"backend":"endaxis","mode":"imported","legacy":legacy,
            "source":if search {"search.winner"} else {"loop"}, "enemyHp":r.enemy_hp}),
        fps: 30,
        period: r.period,
        rounds: r.rounds,
        final_sp: r.final_sp,
        problems: r.problems,
    })
}
