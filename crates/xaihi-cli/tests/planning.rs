#![cfg(feature = "lab")]

use std::process::Command;

fn cli(args: &[&str], ok: bool) -> String {
    let result = Command::new(env!("CARGO_BIN_EXE_xaihi"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        result.status.success(),
        ok,
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(if ok { result.stdout } else { result.stderr }).unwrap()
}

const FAST: &str = "fixtures/axis/build-fast.xai";
const SPACED: &str = "fixtures/axis/build-spaced.xai";
const STEADY: &str = "fixtures/axis/build-steady.xai";

#[test]
fn discover_sources_and_respect_pool() {
    assert!(cli(&["data", "packs"], true).contains("chain-lab"));
    let p = cli(
        &[
            "--pack",
            "chain-lab",
            "data",
            "pool",
            "--roster",
            "lead,link,follow",
            "--gear",
            "battery",
        ],
        true,
    );
    assert!(p.contains("possible=lead.M") && p.contains("possible=link.E"));
    assert!(p.contains("energy=10") && !p.contains("plate"));
    let p = cli(
        &[
            "--pack",
            "chain-lab",
            "data",
            "pool",
            "--roster",
            "follow",
            "--gear",
            "-",
        ],
        true,
    );
    assert!(p.contains("possible=none") && !p.contains("battery"));
    assert!(
        cli(
            &["--pack", "chain-lab", "data", "pool", "--roster", "unknown"],
            false
        )
        .contains("unknown roster")
    );
}

#[test]
fn compare_different_builds_without_a_mode_or_score() {
    let out = cli(
        &[
            "evaluate",
            "--axis",
            FAST,
            "--axis",
            SPACED,
            "--axis",
            STEADY,
            "--min-gap",
            "6",
            "--deadline",
            "38",
            "--must",
            "lead,follow",
            "--actions",
            "M,C,E,U",
            "--min-combos",
            "2",
            "--gear",
            "battery,plate",
            "--require",
            "ult_d",
            "--max-switches",
            "0",
            "--max-inputs",
            "5",
        ],
        true,
    );
    assert_eq!(out.matches(" PASS ").count(), 2);
    assert!(out.contains("min-gap=0 finish=24") && out.contains("reasons=start spacing"));
    assert!(out.contains("D=steady+plate") && out.contains("min-gap=6 finish=38"));
    let tight = cli(
        &[
            "evaluate",
            "--axis",
            FAST,
            "--axis",
            SPACED,
            "--deadline",
            "24",
        ],
        true,
    );
    assert!(
        tight.contains("build-fast.xai main=A PASS") && tight.contains("ult_d ends 36 too late")
    );
}

#[test]
fn inventory_limits_and_missing_actions_are_hard_constraints() {
    let out = cli(
        &[
            "evaluate",
            "--axis",
            FAST,
            "--gear",
            "-",
            "--roster",
            "lead,link,follow,steady",
            "--must",
            "steady",
            "--actions",
            "U,H",
            "--max-inputs",
            "4",
            "--min-combos",
            "3",
        ],
        true,
    );
    for reason in [
        "outside roster burst",
        "missing operator steady",
        "missing gear copy battery",
        "missing accepted action H",
        "input count",
        "insufficient combos",
    ] {
        assert!(out.contains(reason), "{out}");
    }
    let out = cli(
        &[
            "evaluate",
            "--axis",
            FAST,
            "--axis",
            "fixtures/axis/effects.xai",
        ],
        false,
    );
    assert!(out.contains("same pack"));
}

#[test]
fn gear_copies_are_counted_per_build() {
    let path = std::env::temp_dir().join(format!("xaihi-planning-{}.xai", std::process::id()));
    std::fs::write(
        &path,
        include_str!("../../../fixtures/axis/build-steady.xai")
            .replace("lead level=90", "lead level=90 gear=plate"),
    )
    .unwrap();
    for (gear, expected) in [
        ("plate", "missing gear copy plate"),
        ("plate,plate", " PASS "),
    ] {
        let out = cli(
            &["evaluate", "--axis", path.to_str().unwrap(), "--gear", gear],
            true,
        );
        assert!(out.contains(expected), "{out}");
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn retiming_preserves_spacing_and_restores_ultimate_buff() {
    let axis = "fixtures/axis/build-retimed.xai";
    let out = cli(
        &[
            "evaluate",
            "--axis",
            axis,
            "--min-gap",
            "6",
            "--deadline",
            "32",
            "--min-combos",
            "2",
        ],
        true,
    );
    assert!(out.contains(" PASS "));
    for (path, ratio) in [(SPACED, "0/1"), (axis, "1/1")] {
        let trace = cli(
            &[
                "analyze",
                "--axis",
                path,
                "--effects",
                "--focus",
                "ult_d",
                "--compact",
            ],
            true,
        );
        assert!(trace.contains(&format!("coverage D pulse hits={ratio}")));
    }
    assert!(
        cli(&["analyze", "--axis", axis, "--cycles", "5"], true)
            .contains("first-failure-in-declaration-order=none")
    );
}

#[test]
fn timing_intersects_constraints_before_ranking() {
    let mut args = vec![
        "analyze",
        "--axis",
        "fixtures/axis/build-retimed.xai",
        "--timing",
        "combo_c",
        "--range",
        "17..19",
        "--goal",
        "ult_d=24",
        "--complete",
        "--robust",
        "--buff",
        "pulse",
    ];
    assert!(cli(&args, true).contains("pass [17,19]"));
    args.extend(["--min-gap", "6", "--min-combos", "2", "--require", "ult_d"]);
    let out = cli(&args, true);
    assert!(out.contains("margin=0 candidates=[18,18]"), "{out}");
    args.extend(["--gear", "-"]);
    let out = cli(&args, true);
    assert!(out.contains("missing gear copy battery") && !out.contains("margin="));
}

fn orbit(name: &str, args: &[&str]) -> String {
    let path = format!("fixtures/challenge/answers/{name}.xai");
    let mut full = vec![
        "--pack-dir",
        "fixtures/challenge/input",
        args[0],
        "--axis",
        &path,
    ];
    full.extend(&args[1..]);
    cli(&full, true)
}

#[test]
fn cycles_use_relative_deadlines_and_continuous_resources() {
    let out = orbit(
        "daily",
        &[
            "analyze",
            "--cycles",
            "3",
            "--require",
            "burst",
            "--deadline",
            "27",
            "--min-combos",
            "2",
            "--min-gap",
            "4",
            "--max-inputs",
            "5",
        ],
    );
    assert!(out.contains("constraints cycle=3 PASS"), "{out}");
    let out = orbit(
        "energy",
        &["analyze", "--cycles", "2", "--require", "burst"],
    );
    assert!(
        out.contains("constraints cycle=1 PASS")
            && out.contains("constraints cycle=2 FAIL burst@2")
            && out.contains("INSUFFICIENT_ENERGY"),
        "{out}"
    );
    let out = orbit("boundary", &["analyze", "--cycles", "2", "--min-gap", "7"]);
    assert!(
        out.contains("constraints cycle=2 FAIL start spacing"),
        "{out}"
    );
    let prep = orbit(
        "daily",
        &[
            "analyze",
            "--cycles",
            "2",
            "--repeat-from",
            "charge",
            "--deadline",
            "11",
        ],
    );
    assert!(
        prep.contains("constraints preparation FAIL next ends 17 too late")
            && !prep.contains("constraints cycle=1 PASS")
    );
    let out = orbit(
        "contract",
        &[
            "analyze",
            "--cycles",
            "2",
            "--repeat-from",
            "charge",
            "--deadline",
            "11",
            "--require",
            "burst",
            "--max-inputs",
            "2",
        ],
    );
    assert!(out.contains("constraints cycle=2 PASS"), "{out}");
}

#[test]
fn intervals_lock_requests_but_preserve_windows_and_scale_running_cooldowns() {
    let out = orbit("locked", &["evaluate"]);
    assert!(out.contains("first rejected at=4 reason=INPUT_LOCKED(until=8)"));
    let out = orbit("queue", &["evaluate", "--min-combos", "2"]);
    assert!(out.contains("PASS") && out.contains("finish=21"), "{out}");
    let out = orbit("race", &["analyze", "--effects"]);
    assert_eq!(out.matches("reaction=spark").count(), 1);
    assert!(out.contains("mark consumer=first consumed=2 remaining=0"));
}

#[test]
fn alternate_build_and_noncontiguous_timing() {
    let out = orbit(
        "contract",
        &[
            "evaluate",
            "--gear",
            "ring",
            "--actions",
            "M,E,C,U",
            "--max-switches",
            "0",
            "--min-combos",
            "2",
        ],
    );
    assert!(out.contains("PASS"), "{out}");
    assert!(orbit("daily", &["evaluate", "--gear", "ring"]).contains("missing gear copy cell"));
    let out = orbit(
        "sprint",
        &[
            "analyze",
            "--timing",
            "burst",
            "--range",
            "8..11",
            "--goal",
            "next=10",
            "--min-gap",
            "1",
            "--robust",
        ],
    );
    assert!(
        out.contains("pass [9,9]") && out.contains("miss [10,10]") && out.contains("pass [11,11]")
    );
    assert!(
        orbit("sprint", &["analyze", "--effects", "--focus", "burst"])
            .contains("coverage D glow hits=2/2")
    );
}
