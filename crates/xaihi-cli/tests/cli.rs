#![cfg(feature = "lab")]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn repo_path(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(relative)
}

fn pack_dir() -> PathBuf {
    repo_path("fixtures/packs")
}

fn axis_path(name: &str) -> PathBuf {
    repo_path("fixtures/axis").join(name)
}

fn expected_path(name: &str) -> PathBuf {
    repo_path("fixtures/expected").join(name)
}

fn expected(name: &str) -> String {
    fs::read_to_string(expected_path(name)).expect("expected output exists")
}

fn cli() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xaihi"));
    command.current_dir(repo_path("."));
    command.arg("--pack-dir").arg(pack_dir());
    command
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn run(args: &[&str]) -> Output {
    cli()
        .args(args)
        .output()
        .expect("xaihi process should start")
}

#[test]
fn acceptance_scenario_matches_goldens() {
    let validate = cli()
        .arg("validate")
        .arg("--axis")
        .arg(axis_path("acceptance.xai"))
        .output()
        .expect("validate should run");
    assert!(
        validate.status.success(),
        "validate failed: {}",
        stderr(&validate)
    );
    assert_eq!(
        stdout(&validate),
        "valid: pack=synthetic-core slots=2 commands=10 end=150\n"
    );

    let inspect = cli()
        .arg("inspect")
        .arg("--axis")
        .arg(axis_path("acceptance.xai"))
        .output()
        .expect("inspect should run");
    assert!(
        inspect.status.success(),
        "inspect failed: {}",
        stderr(&inspect)
    );
    assert_eq!(stdout(&inspect), expected("acceptance.inspect.txt"));
    assert!(stderr(&inspect).is_empty());

    let track = cli()
        .arg("simulate")
        .arg("--axis")
        .arg(axis_path("acceptance.xai"))
        .output()
        .expect("simulate should run");
    assert!(
        track.status.success(),
        "simulate failed: {}",
        stderr(&track)
    );
    assert_eq!(stdout(&track), expected("acceptance.track.txt"));
    assert!(stderr(&track).is_empty());

    let track_text = stdout(&track);
    let data_rows: Vec<&str> = track_text
        .lines()
        .filter(|line| line.starts_with(|character: char| character.is_ascii_digit()))
        .collect();
    assert_eq!(data_rows.len(), 150, "one row for each simulated frame");
    for row in &data_rows {
        assert_eq!(
            row.split(" | ").count(),
            19,
            "frame column + 18 lane columns"
        );
    }

    let summary = run(&[
        "simulate",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--summary",
    ]);
    assert!(
        summary.status.success(),
        "summary failed: {}",
        stderr(&summary)
    );
    assert_eq!(stdout(&summary), expected("acceptance.summary.txt"));
    assert!(stdout(&summary).contains("c_a2: C A when=ready -> accepted start=65 end=89"));
    assert!(
        stdout(&summary)
            .contains("m_b_before_switch: M B at=25 -> rejected at=25 reason=NOT_MAIN(main=A)")
    );
    assert!(
        stdout(&summary).contains("m_b_after_switch: M B when=ready -> accepted start=55 end=75")
    );
    assert!(stdout(&summary).contains("f20 A C started base=60 delta=-15 ready=65 (c_a1)"));

    let frame_25 = run(&[
        "explain",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--frame",
        "25",
    ]);
    assert!(frame_25.status.success(), "{}", stderr(&frame_25));
    assert_eq!(
        stdout(&frame_25),
        expected("acceptance.explain-frame-25.txt")
    );

    let frame_11 = run(&[
        "explain",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--frame",
        "11",
    ]);
    assert!(frame_11.status.success(), "{}", stderr(&frame_11));
    assert_eq!(
        stdout(&frame_11),
        expected("acceptance.explain-frame-11.txt")
    );

    let command = run(&[
        "explain",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--command",
        "m_b_before_switch",
    ]);
    assert!(command.status.success(), "{}", stderr(&command));
    assert_eq!(
        stdout(&command),
        expected("acceptance.explain-command-m_b_before_switch.txt")
    );

    let second_track = cli()
        .arg("simulate")
        .arg("--axis")
        .arg(axis_path("acceptance.xai"))
        .output()
        .expect("second simulate should run");
    assert!(second_track.status.success());
    assert_eq!(track.stdout, second_track.stdout, "deterministic rerun");
}

#[test]
fn frame_range_and_report_output() {
    let ranged = run(&[
        "simulate",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--from",
        "54",
        "--to",
        "92",
    ]);
    assert!(ranged.status.success(), "{}", stderr(&ranged));
    let text = stdout(&ranged);
    assert!(text.contains(
        "# xaihi track pack=synthetic-core contract=v0.2-sim fps=30 frames=54..92 random=expected\n"
    ));
    let data_rows: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with(|character: char| character.is_ascii_digit()))
        .collect();
    assert_eq!(data_rows.len(), 38);
    assert!(data_rows[0].starts_with("0054 |"));
    assert!(data_rows[37].starts_with("0091 |"));
    assert!(!text.contains("0053 |"));
    assert!(!text.contains("0092 |"));

    let bad_summary_range = run(&[
        "simulate",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--summary",
        "--from",
        "0",
        "--to",
        "10",
    ]);
    assert_eq!(bad_summary_range.status.code(), Some(1));
    assert!(stderr(&bad_summary_range).contains("--from/--to"));

    let out_of_range = run(&[
        "simulate",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--from",
        "0",
        "--to",
        "999",
    ]);
    assert_eq!(out_of_range.status.code(), Some(1));
    assert!(stderr(&out_of_range).contains("outside simulated frames"));

    let report_dir = repo_path("target/test-reports");
    fs::create_dir_all(&report_dir).expect("create test report directory");
    let report_path = report_dir.join(format!("acceptance-{}.txt", std::process::id()));
    let with_report = cli()
        .arg("simulate")
        .arg("--axis")
        .arg(axis_path("acceptance.xai"))
        .arg("--report")
        .arg(&report_path)
        .output()
        .expect("report run should start");
    assert!(with_report.status.success(), "{}", stderr(&with_report));
    assert_eq!(stdout(&with_report), expected("acceptance.track.txt"));
    let report = fs::read_to_string(&report_path).expect("report file should exist");
    assert_eq!(report, expected("acceptance.summary.txt"));
    let partial = cli()
        .args([
            "simulate",
            "--axis",
            "fixtures/axis/acceptance.xai",
            "--from",
            "54",
            "--to",
            "92",
            "--report",
        ])
        .arg(&report_path)
        .output()
        .unwrap();
    assert!(partial.status.success(), "{}", stderr(&partial));
    assert_eq!(stdout(&partial), text);
    assert_eq!(fs::read_to_string(&report_path).unwrap(), report);
    let _ = fs::remove_file(&report_path);
}

#[test]
fn random_mode_flags_are_strict() {
    let seeded = run(&[
        "simulate",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--summary",
        "--mode",
        "seeded",
        "--seed",
        "7",
    ]);
    assert!(seeded.status.success(), "{}", stderr(&seeded));
    assert!(stdout(&seeded).contains("random: seeded seed=7\n"));

    let missing_seed = run(&[
        "simulate",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--summary",
        "--mode",
        "seeded",
    ]);
    assert_eq!(missing_seed.status.code(), Some(1));
    assert!(stderr(&missing_seed).contains("explicit --seed"));

    let stray_seed = run(&[
        "simulate",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--summary",
        "--seed",
        "7",
    ]);
    assert_eq!(stray_seed.status.code(), Some(1));
    assert!(stderr(&stray_seed).contains("only be used with --mode seeded"));
}

#[test]
fn data_commands_and_input_errors() {
    let operators = run(&["--pack", "synthetic-core", "data", "list", "operators"]);
    assert!(operators.status.success(), "{}", stderr(&operators));
    assert!(stdout(&operators).contains("alpha"));
    assert!(stdout(&operators).contains("beta"));
    assert!(stdout(&operators).contains("M,C,U"));

    let alpha = run(&[
        "--pack",
        "synthetic-core",
        "data",
        "show",
        "operator",
        "alpha",
    ]);
    assert!(alpha.status.success(), "{}", stderr(&alpha));
    let alpha_text = stdout(&alpha);
    assert!(
        alpha_text
            .contains("C all cost-sp=1 cost-energy=0 cooldown=60+0=60 duration=24 segments=1")
    );
    assert!(alpha_text.contains("hit +14 coeff=1 poise=5 sp-gain=1 energy-gain=5 statuses=none"));
    assert!(
        alpha_text
            .contains("hit +4 coeff=0.5 poise=3 sp-gain=0 energy-gain=2 statuses=EL x1 enemy")
    );

    let gear = run(&["--pack", "synthetic-core", "data", "show", "gear", "g_cd"]);
    assert!(gear.status.success(), "{}", stderr(&gear));
    assert!(stdout(&gear).contains("delta=-15"));

    let find = run(&["--pack", "synthetic-core", "data", "find", "toy"]);
    assert!(find.status.success(), "{}", stderr(&find));
    assert!(stdout(&find).contains("g_cd"));

    let no_match = run(&[
        "--pack",
        "synthetic-core",
        "data",
        "find",
        "definitely-not-present",
    ]);
    assert!(no_match.status.success());
    assert_eq!(stdout(&no_match), "# no matches\n");

    let unknown_operator = run(&[
        "--pack",
        "synthetic-core",
        "data",
        "show",
        "operator",
        "missing",
    ]);
    assert_eq!(unknown_operator.status.code(), Some(1));
    assert!(stderr(&unknown_operator).contains("unknown operator 'missing'"));

    let unknown_action = cli()
        .arg("validate")
        .arg("--axis")
        .arg(axis_path("invalid_unknown_action.xai"))
        .output()
        .expect("validate invalid action should run");
    assert_eq!(unknown_action.status.code(), Some(1));
    assert!(stderr(&unknown_action).contains("invalid_unknown_action.xai:7:1:"));
    assert!(stderr(&unknown_action).contains("has no H action"));

    let invalid_syntax = cli()
        .arg("validate")
        .arg("--axis")
        .arg(axis_path("invalid_syntax.xai"))
        .output()
        .expect("validate invalid syntax should run");
    assert_eq!(invalid_syntax.status.code(), Some(1));
    assert!(stderr(&invalid_syntax).contains("invalid_syntax.xai:7:"));
    assert!(stderr(&invalid_syntax).contains("invalid at frame 'abc'"));

    let missing_pack_dir = Command::new(env!("CARGO_BIN_EXE_xaihi"))
        .arg("--pack-dir")
        .arg(pack_dir().join("does-not-exist"))
        .arg("validate")
        .arg("--axis")
        .arg(axis_path("acceptance.xai"))
        .output()
        .expect("missing pack dir command should run");
    assert_eq!(missing_pack_dir.status.code(), Some(1));
    assert!(stderr(&missing_pack_dir).contains("cannot read pack file"));

    let unknown_command = run(&[
        "explain",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--command",
        "not_a_command",
    ]);
    assert_eq!(unknown_command.status.code(), Some(1));
    assert!(stderr(&unknown_command).contains("unknown command id 'not_a_command'"));

    let out_of_range_frame = run(&[
        "explain",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--frame",
        "999",
    ]);
    assert_eq!(out_of_range_frame.status.code(), Some(1));
    assert!(stderr(&out_of_range_frame).contains("outside simulated frames"));
}

#[test]
fn equip_preview_reports_cooldown_changes_and_rejects_bad_overrides() {
    let preview = run(&[
        "equip",
        "preview",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--slot",
        "A=",
        "--slot",
        "B=g_cd",
    ]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    let text = stdout(&preview);
    assert!(text.contains("xaihi equip preview"));
    assert!(text.contains("mode: static (no simulation)"));
    assert!(text.contains("  A: g_cd -> -"));
    assert!(text.contains("  B: - -> g_cd"));
    assert!(text.contains(
        "C all cost-sp=1 cost-energy=0 cooldown=60+0=60 (was 60-15=45; effective delta +15 frames)"
    ));
    assert!(text.contains(
        "C all cost-sp=1 cost-energy=0 cooldown=60-15=45 (was 60+0=60; effective delta -15 frames)"
    ));
    assert!(text.contains("attack aggregation from gear.attack_flat/attack_percent"));
    assert!(text.contains("not recalculated"));

    let attack_preview = run(&[
        "equip",
        "preview",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--slot",
        "A=g_attack",
    ]);
    assert!(
        attack_preview.status.success(),
        "{}",
        stderr(&attack_preview)
    );
    let attack_text = stdout(&attack_preview);
    assert!(
        attack_text.contains("A alpha (Alpha) attack=121 (was 100, delta +21) gears=g_attack:")
    );
    assert!(attack_text.contains(
        "C all cost-sp=1 cost-energy=0 cooldown=60+0=60 (was 60-15=45; effective delta +15 frames)"
    ));

    let gear = run(&[
        "--pack",
        "synthetic-core",
        "data",
        "show",
        "gear",
        "g_attack",
    ]);
    assert!(gear.status.success(), "{}", stderr(&gear));
    let gear_text = stdout(&gear);
    assert!(gear_text.contains("attack_flat: 10"));
    assert!(gear_text.contains("attack_percent: 0.1"));

    let unknown = run(&[
        "equip",
        "preview",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--slot",
        "A=no_such_gear",
    ]);
    assert!(!unknown.status.success());
    assert!(stderr(&unknown).contains("unknown gear 'no_such_gear'"));

    let duplicate = run(&[
        "equip",
        "preview",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--slot",
        "A=g_cd,g_cd",
    ]);
    assert!(!duplicate.status.success());
    assert!(stderr(&duplicate).contains("appears more than once"));

    let malformed = run(&[
        "equip",
        "preview",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--slot",
        "A",
    ]);
    assert!(!malformed.status.success());
    assert!(stderr(&malformed).contains("must use SLOT=GEAR"));
}

#[test]
fn inspect_is_static_and_uses_normal_validation() {
    let inspected = run(&["inspect", "--axis", "fixtures/axis/acceptance.xai"]);
    assert!(inspected.status.success(), "{}", stderr(&inspected));
    let text = stdout(&inspected);
    assert!(
        text.contains("C all cost-sp=1 cost-energy=0 cooldown=60-15=45 duration=24 segments=1")
    );
    assert!(text.contains("hit +14 coeff=1 poise=5 sp-gain=1 energy-gain=5 statuses=none"));
    assert!(text.contains("initial-main: A"));
    assert!(text.contains("limitations:\n"));
    assert!(!text.contains("never-ready"));

    let invalid = run(&[
        "inspect",
        "--axis",
        "fixtures/axis/invalid_unknown_action.xai",
    ]);
    assert_eq!(invalid.status.code(), Some(1));
    assert!(stderr(&invalid).contains("has no H action"));
}

#[test]
fn perlica_reference_slice_runs() {
    let validate = run(&["validate", "--axis", "fixtures/axis/perlica-basic.xai"]);
    assert!(validate.status.success(), "{}", stderr(&validate));
    assert_eq!(
        stdout(&validate),
        "valid: pack=perlica-r9 slots=1 commands=5 end=720\n"
    );

    let inspect = run(&["inspect", "--axis", "fixtures/axis/perlica-basic.xai"]);
    assert!(inspect.status.success(), "{}", stderr(&inspect));
    assert_eq!(stdout(&inspect), expected("perlica-basic.inspect.txt"));

    let summary = run(&[
        "simulate",
        "--axis",
        "fixtures/axis/perlica-basic.xai",
        "--summary",
    ]);
    assert!(summary.status.success(), "{}", stderr(&summary));
    assert_eq!(stdout(&summary), expected("perlica-basic.summary.txt"));
    let summary_text = stdout(&summary);
    assert!(summary_text.contains("m1: M A at=0 -> accepted start=0 end=106"));
    assert!(summary_text.contains("e1: E A when=ready -> accepted start=106 end=131"));
    assert!(summary_text.contains("c1: C A at=150 -> accepted start=150 end=178"));
    assert!(summary_text.contains("u1: U A at=300 -> accepted start=300 end=363"));
    assert!(summary_text.contains("m2: M A at=400 -> accepted start=400 end=506"));
    assert!(summary_text.contains("f89 sp 220->235 gain(M) (m1)"));
    assert!(summary_text.contains("f130 A.energy 65->75 gain(E) (e1)"));
    assert!(summary_text.contains("f150 sp 255->155 cost(C) (c1)"));
    assert!(summary_text.contains("f163 A.energy 75->80 gain(C) (c1)"));
    assert!(summary_text.contains("f300 A.energy 80->0 cost(U) (u1)"));
    assert!(summary_text.contains("f106 A E started base=600 delta=+0 ready=706 (e1)"));
    assert!(summary_text.contains("f89 A E combo-window-until=239 (m1)"));
    assert!(summary_text.contains("f489 A E combo-window-until=639 (m2)"));
    assert!(summary_text.contains("hits: 17"));
    assert!(summary_text.contains("damage: 6599.34"));
    assert!(summary_text.contains("poise damage: 70"));
    assert!(summary_text.contains("sp-max: 300"));
    assert!(summary_text.contains("sp-regen: 4 per 15 frames"));
    assert!(summary_text.contains("  sp: 300"));

    let final_strike = run(&[
        "explain",
        "--axis",
        "fixtures/axis/perlica-basic.xai",
        "--frame",
        "89",
    ]);
    assert!(final_strike.status.success(), "{}", stderr(&final_strike));
    assert!(stdout(&final_strike).contains(
        "hit: m1 M A -> E1 segment=4 damage=309.06 poise-dmg=15 hp=98615.29 poise-after=985"
    ));

    let operator = run(&[
        "--pack",
        "perlica-r9",
        "data",
        "show",
        "operator",
        "perlica",
    ]);
    assert!(operator.status.success(), "{}", stderr(&operator));
    let operator_text = stdout(&operator);
    assert!(
        operator_text
            .contains("C all cost-sp=100 cost-energy=0 cooldown=0+0=0 duration=28 segments=1")
    );
    assert!(
        operator_text
            .contains("E all cost-sp=0 cost-energy=0 cooldown=600+0=600 duration=25 segments=1")
    );
    assert!(operator_text.contains("Final Strike"));
    assert!(operator_text.contains("energy-max: 80"));
    assert!(operator_text.contains("provenance:"));
    assert!(operator_text.contains("warfarin.wiki"));

    let find = run(&["--pack", "perlica-r9", "data", "find", "佩丽卡"]);
    assert!(find.status.success(), "{}", stderr(&find));
    assert!(stdout(&find).contains("perlica"));
}

#[test]
fn rotation_analysis_reports_combo_windows_and_resources() {
    let analysis = run(&["analyze", "--axis", "fixtures/axis/perlica-basic.xai"]);
    assert!(analysis.status.success(), "{}", stderr(&analysis));
    assert_eq!(stdout(&analysis), expected("perlica-basic.analysis.txt"));
    let text = stdout(&analysis);
    assert!(text.contains("accepted=5 rejected=0 never-ready=0 not-reached=0"));
    assert!(text.contains(
        "A E requires=main-final-strike window=150: opened=2 refreshed=0 consumed=1 expired=1 still-open=0 avg-consume-delay=17 frames"
    ));
    assert!(text.contains("M A -> A E: opened=2 used=1 expired=1"));
    assert!(text.contains("sp: start=200 end=300 min=155 max=300 gained=200 spent=100"));
    assert!(text.contains("A.energy: start=65 end=0 min=0 max=80 gained=15 spent=80"));
    assert!(text.contains("A E: 1 trigger window(s) expired unused"));
}

#[test]
fn summary_source_and_explain_agree_on_reaction_timing() {
    let summary = run(&[
        "simulate",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--summary",
    ]);
    assert!(summary.status.success());
    let summary_text = stdout(&summary);
    assert!(summary_text.contains("f11 E1 reaction r1 consumed=2 tag=attachment -> RX x1 (c_b)"));
    assert!(summary_text.contains("f75 E1 reaction r1 consumed=2 tag=attachment -> RX x1 (c_a2)"));
    assert!(summary_text.contains("f135 E1 RX expired 1->0 expires=none"));
    assert!(summary_text.contains("hits: 13"));
    assert!(summary_text.contains("damage: 850"));
    assert!(summary_text.contains("poise damage: 47"));

    let frame_75 = run(&[
        "explain",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--frame",
        "75",
    ]);
    assert!(frame_75.status.success());
    let explain_text = stdout(&frame_75);
    assert!(explain_text.contains("reaction: E1 r1 consumed=2 tag=attachment -> RX x1 (c_a2)"));
    assert!(explain_text.contains("status: E1 RX refreshed 1->1 expires=135 (c_a2)"));

    let never_ready = run(&[
        "explain",
        "--axis",
        "fixtures/axis/acceptance.xai",
        "--command",
        "u_a_never",
    ]);
    assert!(never_ready.status.success(), "{}", stderr(&never_ready));
    assert!(
        stdout(&never_ready)
            .contains("outcome: never-ready reason=INSUFFICIENT_ENERGY(need=999, have=22)")
    );
}

#[test]
fn second_combo_depends_on_window_overlap_with_cooldown() {
    for (axis, window, outcome, counts) in [
        (
            "fixtures/axis/perlica-early.xai",
            "f489",
            "never-ready",
            "consumed=1 expired=1",
        ),
        (
            "fixtures/axis/perlica-aligned.xai",
            "f669",
            "accepted start=706 end=731",
            "consumed=2 expired=0",
        ),
    ] {
        for (id, needle) in [("e1", "ready=706"), ("m2", window), ("e2", outcome)] {
            let output = run(&["explain", "--axis", axis, "--command", id]);
            assert!(output.status.success(), "{}", stderr(&output));
            assert!(stdout(&output).contains(needle), "{}", stdout(&output));
        }
        let output = run(&["analyze", "--axis", axis]);
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(stdout(&output).contains(counts), "{}", stdout(&output));
    }
}

#[test]
fn compact_analysis_preserves_failures_once() {
    let output = run(&[
        "analyze",
        "--axis",
        "fixtures/axis/perlica-early.xai",
        "--compact",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert_eq!(text.matches("e2 E A when=ready: never-ready").count(), 1);
    assert!(text.contains("M A -> A E: opened=2 used=1 expired=1"));
    assert!(!text.contains("notes:"));
}

fn analyze_lab(axis: &str, args: &[&str]) -> String {
    let dir = repo_path("target/test-axes");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!(
        "{}-{:?}.xai",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::write(&path, axis).unwrap();
    let output = cli()
        .args(["analyze", "--axis"])
        .arg(&path)
        .args(args)
        .output()
        .unwrap();
    fs::remove_file(path).unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    stdout(&output)
}

const LAB: &str = include_str!("../../../fixtures/axis/effects.xai");

#[test]
fn observed_wait_spans_explain_a_missed_window() {
    let out = run(&[
        "analyze",
        "--axis",
        "fixtures/axis/perlica-early.xai",
        "--compact",
    ]);
    assert!(stdout(&out).contains("e2: m2 opened [489,639); cooldown ready=706"));
    let trace = run(&[
        "explain",
        "--axis",
        "fixtures/axis/perlica-early.xai",
        "--command",
        "e2",
    ]);
    for span in [
        "[400,506): ACTOR_BUSY",
        "[506,706): ON_COOLDOWN",
        "[706,750): COMBO_NOT_READY",
    ] {
        assert!(stdout(&trace).contains(span));
    }
}

#[test]
fn effect_reads_follow_same_frame_resolution_and_expiry() {
    let out = analyze_lab(LAB, &["--effects"]);
    assert!(out.contains("coverage B boost hits=2/4"));
    assert_eq!(out.matches("damage=120 ").count(), 2);
    assert_eq!(out.matches("damage=100 ").count(), 2);
    assert!(out.contains("last-source=relay/relay"));
    let swapped = LAB
        .replace("A source", "B source")
        .replace("B receiver", "A receiver")
        .replace("C B", "C A")
        .replace("E A", "E B");
    assert!(analyze_lab(&swapped, &["--effects"]).contains("coverage A boost hits=1/4"));
}

#[test]
fn independent_internal_cooldown_and_stack_cap() {
    let axis = LAB.replace("gear=relay", "gear=short_icd").replace(
        "E A at=100 id=relay",
        "E A at=0 id=e1\nE A at=60 id=e2\nE A at=120 id=e3",
    );
    let out = analyze_lab(&axis, &["--effects"]);
    assert!(out.contains("long Stacked stacks=2 until=210"));
    assert!(out.contains("long Refreshed stacks=2 until=270"));
    assert_eq!(out.matches("damage=120 ").count(), 4);
    let slow = analyze_lab(&axis.replace("short_icd", "long_icd"), &["--effects"]);
    assert!(slow.contains("cannot self-stack"));
    assert!(slow.contains("coverage B long hits=3/4"));
    let own = LAB.replace("source level=90", "source level=90 gear=echo");
    let out = analyze_lab(&own, &["--effects"]);
    assert!(out.contains("coverage A boost hits=1/2"));
    assert!(out.contains("coverage B boost hits=2/4"));
}

#[test]
fn cycle_replay_keeps_resources_and_cooldowns() {
    let out = analyze_lab(LAB, &["--cycles", "5"]);
    assert!(out.contains("cycle=5 sp=0 delta=-5"));
    assert!(out.contains("sp-net=-25 sustainability=unproven"));
    assert!(analyze_lab(LAB, &["--cycles", "6"]).contains("burst@6 rejected"));
    let perlica = run(&[
        "analyze",
        "--axis",
        "fixtures/axis/perlica-aligned.xai",
        "--cycles",
        "3",
    ]);
    assert!(stdout(&perlica).contains("e1@2 never-ready"));
    assert!(stdout(&perlica).contains("blocked-by=e1@2"));
}

#[test]
fn timing_checks_edges_and_incomplete_actions() {
    let axis = "fixtures/axis/perlica-aligned.xai";
    let out = run(&[
        "analyze", "--axis", axis, "--timing", "m2", "--range", "467..601", "--goal", "e2=706",
    ]);
    assert!(stdout(&out).contains("pass [468,600] count=133 tested-slack=-112/+20"));
    for (t, goal, expect) in [
        ("619..619", "e2=725", "pass"),
        ("620..620", "e2=726", "miss"),
    ] {
        let r = run(&[
            "analyze",
            "--axis",
            axis,
            "--timing",
            "m2",
            "--range",
            t,
            "--goal",
            goal,
            "--complete",
        ]);
        assert!(stdout(&r).contains(&format!("{expect} [")));
    }
    assert!(
        !run(&[
            "analyze", "--axis", axis, "--timing", "e2", "--range", "1..5", "--goal", "e2=706"
        ])
        .status
        .success()
    );
    let incomplete =
        include_str!("../../../fixtures/axis/perlica-aligned.xai").replace("at=580", "at=620");
    assert!(analyze_lab(&incomplete, &["--compact"]).contains("e2 incomplete: planned end=751"));
}

#[test]
fn semantic_diff_rejects_confounds_and_reverses() {
    let a = "fixtures/axis/perlica-early.xai";
    let b = "fixtures/axis/perlica-aligned.xai";
    let compare = |l: &str, r: &str| run(&["diff", "--old", l, "--new", r]);
    assert!(stdout(&compare(a, a)).contains("no semantic differences"));
    assert!(stdout(&compare(a, b)).contains("end A.energy: 0 -> 10"));
    assert!(stdout(&compare(b, a)).contains("end A.energy: 10 -> 0"));
    assert!(!compare(a, "fixtures/axis/effects.xai").status.success());
    assert!(
        !compare(a, "fixtures/axis/perlica-basic.xai")
            .status
            .success()
    );
}

#[test]
fn observed_hit_trace_checks_values_and_order() {
    let args = [
        "analyze",
        "--axis",
        "fixtures/axis/effects.xai",
        "--verify-hits",
    ];
    let reference = include_str!("../../../fixtures/expected/effects.hits");
    let ok = cli()
        .args(args)
        .arg(expected_path("effects.hits"))
        .output()
        .unwrap();
    assert!(stdout(&ok).contains("matched 6 ordered hits"));
    let path = repo_path("target").join(format!("trace-{}.hits", std::process::id()));
    for (value, why) in [
        ("100 burst 119 0", "damage:"),
        ("101 burst 120 0", "order/timing:"),
        ("100 burst NaN 0", "finite"),
    ] {
        fs::write(&path, reference.replace("100 burst 120 0", value)).unwrap();
        let result = cli().args(args).arg(&path).output().unwrap();
        assert!(!result.status.success());
        assert!(stderr(&result).contains(why));
    }
    fs::remove_file(path).unwrap();
}

#[test]
fn preparation_runs_once_and_when_ready_waits_for_release() {
    let text = LAB.replace("at=100", "at=160");
    let out = analyze_lab(&text, &["--cycles", "3", "--repeat-from", "relay"]);
    assert!(out.contains("prep=160 period=20"));
    assert!(out.contains("preparation end=160 sp=20"));
    assert!(out.contains("sp-net=+0"));
    let ready = LAB.replace("at=100", "when=ready");
    let out = analyze_lab(&ready, &["--cycles", "3"]);
    assert!(out.contains("first-start-shift=none"));
}

#[test]
fn conditional_equipment_and_coverage_constraint() {
    let with_gear =
        |gear: &str| LAB.replace("source level=90", &format!("source level=90 gear={gear}"));
    assert!(analyze_lab(&with_gear("charge"), &["--compact"]).contains("A.energy: start=0 end=0"));
    assert!(
        analyze_lab(&with_gear("echo,charge"), &["--compact"]).contains("A.energy: start=0 end=10")
    );
    let out = analyze_lab(
        &LAB.replace("gear=relay", "gear=short_icd"),
        &[
            "--timing",
            "relay",
            "--range",
            "0..101",
            "--goal",
            "burst=0",
            "--buff",
            "long",
            "--complete",
        ],
    );
    assert!(out.contains("pass [1,99]"), "{out}");
}

#[test]
fn compact_focus_keeps_causal_history_and_robust_boundaries() {
    let out = analyze_lab(LAB, &["--effects", "--focus", "burst", "--compact"]);
    assert!(out.contains("last-source=relay/relay"));
    assert!(out.contains("missed=boost last-removal=Expired@150"));
    assert!(!out.contains("A relay segment"));
    let out = analyze_lab(&LAB.replace("end 180", "end 150"), &["--compact"]);
    assert!(out.contains("burst truncated hits: 3/4"));
    let out = run(&[
        "analyze",
        "--axis",
        "fixtures/axis/perlica-aligned.xai",
        "--timing",
        "m2",
        "--range",
        "467..601",
        "--goal",
        "e2=706",
        "--complete",
        "--robust",
    ]);
    assert!(stdout(&out).contains("margin=66 candidates=[534,534]"));
}

#[test]
fn guide_is_available_without_a_pack() {
    let output = run(&["--pack", "nonexistent", "guide"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        include_str!("../../../skills/xaihi/rotation.md")
    );
}
