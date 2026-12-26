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

fn cli() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xaihi"));
    command.current_dir(repo_path("."));
    command.arg("--pack-dir").arg(repo_path("fixtures/packs"));
    command
}

fn run(args: &[&str]) -> Output {
    cli()
        .args(args)
        .output()
        .expect("xaihi process should start")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn explain(axis: &str, flag: &str, value: &str) -> String {
    let output = run(&["explain", "--axis", axis, flag, value]);
    assert!(output.status.success(), "{}", stderr(&output));
    stdout(&output)
}

fn analyze(axis: &str) -> String {
    let output = run(&["analyze", "--axis", axis]);
    assert!(output.status.success(), "{}", stderr(&output));
    stdout(&output)
}

#[test]
fn four_slot_chain_order_and_concurrency() {
    let validate = run(&["validate", "--axis", "fixtures/axis/chain-ok.xai"]);
    assert!(validate.status.success(), "{}", stderr(&validate));
    assert_eq!(
        stdout(&validate),
        "valid: pack=chain-lab slots=4 commands=4 end=60\n"
    );

    let analysis = analyze("fixtures/axis/chain-ok.xai");
    assert!(analysis.contains("accepted=4 rejected=0 never-ready=0 not-reached=0"));
    assert!(analysis.contains(
        "B E requires=main-final-strike window=30: opened=1 refreshed=0 consumed=1 expired=0 still-open=0 avg-consume-delay=2 frames"
    ));
    assert!(analysis.contains(
        "C E requires=ally-combo-hit window=20: opened=1 refreshed=0 consumed=1 expired=0 still-open=0 avg-consume-delay=2 frames"
    ));
    assert!(analysis.contains("M A -> B E: opened=1 used=1 expired=0"));
    assert!(analysis.contains("E B -> C E: opened=1 used=1 expired=0"));
    assert!(analysis.contains("A lead: started=1 busy=12 idle=48"));
    assert!(analysis.contains("B link: started=1 busy=8 idle=52"));
    assert!(analysis.contains("C follow: started=1 busy=8 idle=52"));
    assert!(analysis.contains("D burst: started=1 busy=10 idle=50"));

    let frame_4 = explain("fixtures/axis/chain-ok.xai", "--frame", "4");
    assert!(frame_4.contains("[s0002][resolution] hit: main_m M A -> E1"));
    assert!(frame_4.contains("[s0003][resolution] combo window: B E until=34 (main_m)"));

    let main_trace = explain("fixtures/axis/chain-ok.xai", "--command", "main_m");
    assert!(main_trace.contains("outcome: accepted start=0 end=12"));

    let frame_6 = explain("fixtures/axis/chain-ok.xai", "--frame", "6");
    let combo_b = frame_6
        .find("command combo_b accepted: E B at=6")
        .expect("combo_b accepted at frame 6");
    let burst_d = frame_6
        .find("command burst_d accepted: C D at=6")
        .expect("burst_d accepted at frame 6");
    assert!(
        combo_b < burst_d,
        "same-frame input order follows declaration"
    );
    assert!(frame_6.contains("action started: combo_b E B segment=1 action-end=14"));
    assert!(frame_6.contains("action started: burst_d C D segment=1 action-end=16"));

    let frame_8 = explain("fixtures/axis/chain-ok.xai", "--frame", "8");
    assert!(frame_8.contains("[s0008][resolution] hit: combo_b E B -> E1"));
    assert!(frame_8.contains("[s0009][resolution] combo window: C E until=28 (combo_b)"));

    let combo_b_trace = explain("fixtures/axis/chain-ok.xai", "--command", "combo_b");
    assert!(combo_b_trace.contains("outcome: accepted start=6 end=14"));
    assert!(combo_b_trace.contains("f8 [s0008][resolution] hit: combo_b E B -> E1"));
    assert!(combo_b_trace.contains("f8 [s0009][resolution] combo window: C E until=28 (combo_b)"));

    let combo_c_trace = explain("fixtures/axis/chain-ok.xai", "--command", "combo_c");
    assert!(combo_c_trace.contains("outcome: accepted start=10 end=18"));
    assert!(combo_c_trace.contains("f12 [s0014][resolution] hit: combo_c E C -> E1"));
}

#[test]
fn only_c_request_frame_changes_miss_at_exclusive_window_boundary() {
    let ok = fs::read_to_string(repo_path("fixtures/axis/chain-ok.xai")).expect("ok axis exists");
    let miss =
        fs::read_to_string(repo_path("fixtures/axis/chain-miss.xai")).expect("miss axis exists");
    assert_eq!(
        ok.replace("E C at=10 id=combo_c", "E C at=28 id=combo_c"),
        miss
    );

    let analysis = analyze("fixtures/axis/chain-miss.xai");
    assert!(analysis.contains("accepted=3 rejected=1 never-ready=0 not-reached=0"));
    assert!(
        analysis.contains("combo_c E C at=28: rejected at frame 28 (COMBO_NOT_READY(action=E))")
    );
    assert!(analysis.contains(
        "C E requires=ally-combo-hit window=20: opened=1 refreshed=0 consumed=0 expired=1 still-open=0 avg-consume-delay=-"
    ));
    assert!(analysis.contains("E B -> C E: opened=1 used=0 expired=1"));

    let combo_c_trace = explain("fixtures/axis/chain-miss.xai", "--command", "combo_c");
    assert!(combo_c_trace.contains("outcome: rejected at=28 reason=COMBO_NOT_READY(action=E)"));
    assert!(combo_c_trace.contains("f28 [s0014][input] command combo_c rejected: E C at=28"));

    let frame_28 = explain("fixtures/axis/chain-miss.xai", "--frame", "28");
    assert_eq!(
        frame_28,
        "frame 28\nevents:\n  [s0014][input] command combo_c rejected: E C at=28 reason=COMBO_NOT_READY(action=E)\n"
    );
    assert_eq!(
        explain("fixtures/axis/chain-ok.xai", "--frame", "28"),
        "frame 28\nevents: none\n"
    );
}

#[test]
fn diff_reports_lost_start_window_and_hit() {
    let default = run(&[
        "diff",
        "--old",
        "fixtures/axis/chain-ok.xai",
        "--new",
        "fixtures/axis/chain-miss.xai",
    ]);
    assert!(default.status.success(), "{}", stderr(&default));
    let text = stdout(&default);
    assert!(text.contains("first changed start f10: combo_c lost start"));
    assert!(text.contains(
        "combo C E: opened=1 consumed=1 expired=0 avg-delay=2 -> opened=1 consumed=0 expired=1 avg-delay=-"
    ));
    assert!(text.contains(
        "command combo_c: E C at=10 accepted start=10 end=18 -> E C at=28 rejected at=28 reason=COMBO_NOT_READY(action=E)"
    ));
    assert!(text.contains("1 event differences omitted; use --details"));
    assert!(!text.contains("combo_c hit#1"));

    let detailed = run(&[
        "diff",
        "--old",
        "fixtures/axis/chain-ok.xai",
        "--new",
        "fixtures/axis/chain-miss.xai",
        "--details",
    ]);
    assert!(detailed.status.success(), "{}", stderr(&detailed));
    assert!(stdout(&detailed).contains("combo_c hit#1: f12 damage=100 modifiers=[] -> -"));
}
