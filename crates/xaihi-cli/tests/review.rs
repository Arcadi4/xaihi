use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn run(args: &[&str], input: Option<&Value>) -> Output {
    command("review", args, input)
}

fn command(name: &str, args: &[&str], input: Option<&Value>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xaihi"));
    cmd.current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .arg(name)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(report) = input {
        let mut child = cmd.stdin(Stdio::piped()).spawn().unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(report.to_string().as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    } else {
        cmd.output().unwrap()
    }
}

fn parse(out: Output) -> Value {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn report() -> Value {
    json!({
        "schema":"xaihi.endaxis.loop.v1", "backend":"endaxis", "fps":30,
        "ok":true, "period":60, "cycles":2, "initialSp":100, "finalSp":101,
        "minSp":5, "spDelta":1, "enemyHp":10000, "problems":[],
        "rounds":[
            {"round":1,"planned":4,"started":4,"combos":2,"damageCasts":4,
             "openingSp":100,"closingSp":105,"switches":0},
            {"round":2,"planned":4,"started":4,"combos":1,"damageCasts":3,
             "openingSp":105,"closingSp":100,"switches":1}
        ]
    })
}

#[cfg(feature = "lab")]
#[test]
fn native_reuses_continuous_simulation_and_explains_blocked_inputs() {
    let ok = parse(run(
        &[
            "native",
            "--axis",
            "fixtures/axis/chain-ok.xai",
            "--cycles",
            "3",
            "--min-combos",
            "2",
            "--max-inputs",
            "4",
            "--max-switches",
            "0",
            "--rounds",
        ],
        None,
    ));
    assert_eq!(ok["origin"]["pack"], "chain-lab");
    assert_eq!(ok["ok"], true);
    assert_eq!(ok["combos"], 6);
    assert_eq!(ok["damageCasts"], 12);
    assert_eq!(ok["rounds"][2]["started"], 4);

    let miss = parse(run(
        &["native", "--axis", "fixtures/axis/chain-miss.xai"],
        None,
    ));
    assert_eq!(miss["executionOk"], false);
    assert_eq!(miss["firstProblem"]["id"], "combo_c");
    assert_eq!(miss["firstProblem"]["frame"], 28);
    assert!(
        miss["firstProblem"]["reason"]
            .as_str()
            .unwrap()
            .contains("COMBO_NOT_READY")
    );
    assert_eq!(miss["lastDelta"], Value::Null);
    assert!(
        !run(
            &[
                "native",
                "--axis",
                "fixtures/axis/chain-ok.xai",
                "--cycles",
                "0"
            ],
            None
        )
        .status
        .success()
    );
}

#[cfg(feature = "lab")]
#[test]
fn review_applies_same_limits_independently_of_backend() {
    let limits = ["--max-inputs", "3", "--min-combos", "3"];
    let mut args = vec![
        "native",
        "--axis",
        "fixtures/axis/chain-ok.xai",
        "--cycles",
        "2",
    ];
    args.extend(limits);
    let native = parse(run(&args, None));
    let mut args = vec!["endaxis", "--report", "-"];
    args.extend(limits);
    let external = parse(run(&args, Some(&report())));
    assert_eq!(external["schema"], "xaihi.review.v1");
    assert_eq!(external["executionOk"], true);
    assert_eq!(external["ok"], false);
    assert_eq!(external["violations"], native["violations"]);
    assert_eq!(external["violations"][0]["rounds"], json!([1, 2]));
    assert!(external.get("rounds").is_none());
}

#[test]
fn imported_result_distinguishes_boundaries_constraints_and_execution() {
    let raw = report();
    let search =
        json!({"ok":true, "cycles":2, "winner":raw, "attempts":[{"period":60,"failure":null}]});
    let r = parse(run(
        &[
            "endaxis",
            "--report",
            "-",
            "--min-combos",
            "2",
            "--max-switches",
            "0",
            "--no-sp-loss",
        ],
        Some(&search),
    ));
    assert_eq!(r["origin"]["source"], "search.winner");
    assert_eq!(r["spDelta"], 1.0);
    assert_eq!(r["lastDelta"], -5.0);
    assert_eq!(r["violations"].as_array().unwrap().len(), 3);
    assert_eq!(r["violations"][0]["rounds"], json!([2]));

    let mut forced = raw;
    forced["ok"] = json!(false);
    forced["problems"] =
        json!([{"frame":60,"event":"SkillCostUnavailableAtStart","id":"r2-step-1"}]);
    let r = parse(run(&["endaxis", "--report", "-"], Some(&forced)));
    assert_eq!(r["started"], 8);
    assert_eq!(r["ok"], false);
    assert_eq!(r["firstProblem"]["frame"], 60);
}

#[test]
fn legacy_report_does_not_invent_switch_counts() {
    let mut old = report();
    for k in ["backend", "schema", "fps", "initialSp"] {
        old.as_object_mut().unwrap().remove(k);
    }
    for r in old["rounds"].as_array_mut().unwrap() {
        r.as_object_mut().unwrap().remove("switches");
    }
    let args = ["endaxis", "--report", "-", "--max-switches", "0"];
    let r = parse(run(&args[..3], Some(&old)));
    assert_eq!(r["ok"], true);
    assert_eq!(r["origin"]["legacy"], true);
    assert_eq!(r["switches"], Value::Null);
    let r = parse(run(&args, Some(&old)));
    assert_eq!(r["ok"], false);
    assert_eq!(r["violations"][0]["reason"], "switch count unavailable");
}

#[test]
fn malformed_and_mismatched_evidence_is_rejected() {
    let bad = |input: &Value| {
        let out = run(&["endaxis", "--report", "-"], Some(input));
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
    };
    for (path, value) in [
        ("/backend", json!("native")),
        ("/fps", json!(60)),
        ("/cycles", json!(3)),
        ("/rounds/1/openingSp", json!(50)),
        ("/rounds/0/started", json!(2)),
        ("/rounds/1/switches", Value::Null),
        ("/spDelta", json!(0)),
        ("/ok", json!(false)),
        ("/schema", json!("future")),
    ] {
        let mut raw = report();
        *raw.pointer_mut(path).unwrap() = value;
        bad(&raw);
    }
    bad(&json!({"ok":false,"winner":report()}));
    bad(&json!({"kind":"EndaxisProject"}));
    bad(&json!({"ok":true,"samples":[]}));
}

#[cfg(feature = "lab")]
#[test]
fn native_tolerance_finds_delayed_window_and_preserves_simultaneous_inputs() {
    let scan = |axis, steps| {
        command(
            "tolerance",
            &[
                "native",
                "--axis",
                axis,
                "--steps",
                steps,
                "--cycles",
                "3",
                "--radius",
                "20",
                "--min-combos",
                "2",
            ],
            None,
        )
    };
    let axis = "fixtures/axis/chain-ok.xai";
    let result = parse(scan(axis, "combo_c"));
    assert_eq!(result["schema"], "xaihi.tolerance.v1");
    assert_eq!(result["baseline"]["ok"], true);
    assert_eq!(result["ok"], false);
    assert_eq!(result["testedMargin"], 1);
    let step = &result["steps"][0];
    assert_eq!(step["passingOffsets"], json!([[-1, 17]]));
    assert_eq!(step["earlyFailure"]["firstProblem"]["frame"], 8);
    assert_eq!(step["lateFailure"]["firstProblem"]["frame"], 28);
    let tied = parse(scan(axis, "combo_b,burst_d,combo_c"));
    assert_eq!(tied["testedMargin"], 0);
    assert_eq!(tied["limitingSteps"], json!(["combo_b", "burst_d"]));
    assert_eq!(tied["steps"][0]["lateFailure"]["event"], "ScheduleBoundary");
    let miss = parse(scan("fixtures/axis/chain-miss.xai", "combo_c"));
    assert_eq!(miss["baseline"]["ok"], false);
    assert!(miss["testedMargin"].is_null());
    assert_eq!(miss["steps"], json!([]));
    assert!(!scan(axis, "combo_b,combo_b").status.success());
    assert!(!scan(axis, "missing").status.success());
    assert!(
        !scan("fixtures/axis/acceptance.xai", "c_a1")
            .status
            .success()
    );
}

fn batch() -> Value {
    let mut changed = report();
    changed["rounds"][1]["combos"] = json!(0);
    json!({
        "schema":"xaihi.offsets.v1","radius":2,"base":report(),
        "samples":[{"id":"a","frame":10,"runs":[
            {"delta":-2,"report":report()},{"delta":-1,"report":changed},
            {"delta":1,"report":report()},{"delta":2,"report":report()}
        ]}]
    })
}

fn grid() -> Value {
    let input = json!({"operator":"unit","action":"comboSkill","skillKey":"unit_combo"});
    let mut runs = Vec::new();
    for a in -1..=1 {
        for b in -1..=1 {
            if (a, b) != (0, 0) {
                runs.push(json!({"deltas":[a,b],"report":report()}));
            }
        }
    }
    json!({"schema":"xaihi.grid.v1","base":report(),"offsets":[-1,0,1],
        "steps":[{"id":"a","frame":10,"input":input},{"id":"b","frame":20,"input":input}],
        "runs":runs})
}

#[test]
fn simultaneous_offsets_are_discrete_and_reuse_round_constraints() {
    let check = |evidence: &Value, min| {
        parse(command(
            "tolerance",
            &["endaxis", "--report", "-", "--min-combos", min],
            Some(evidence),
        ))
    };
    let mut data = grid();
    data["runs"][5]["report"]["rounds"][1]["combos"] = json!(0);
    let relaxed = check(&data, "0");
    assert_eq!(relaxed["passedPoints"], 9);
    assert!(relaxed.get("testedMargin").is_none());
    let strict = check(&data, "1");
    assert_eq!(strict["baseline"]["ok"], true);
    assert_eq!(strict["ok"], false);
    assert_eq!(strict["passedPoints"], 8);
    assert_eq!(strict["failedOffsets"], json!([[1, -1]]));
    assert_eq!(
        strict["firstFailure"]["violations"][0]["rounds"],
        json!([2])
    );
    data["runs"][0]["report"] = Value::Null;
    let boundary = check(&data, "0");
    assert_eq!(boundary["scheduleBoundaries"], 1);
    assert_eq!(boundary["firstFailure"]["event"], "ScheduleBoundary");
    let invalid = check(&data, "2");
    assert_eq!(invalid["baseline"]["ok"], false);
    assert_eq!(invalid["passedPoints"], Value::Null);
}

#[test]
fn grid_must_be_complete_and_consistent_even_for_failed_baselines() {
    let bad = |data: &Value| {
        let out = command(
            "tolerance",
            &["endaxis", "--report", "-", "--require-target-check"],
            Some(data),
        );
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        String::from_utf8(out.stderr).unwrap()
    };
    for (path, value) in [
        ("/runs", json!([])),
        ("/runs/0/deltas", json!([0, 0])),
        ("/runs/0/deltas", json!([1, 1])),
        ("/runs/0/deltas", json!([1, -2])),
        ("/steps/1/id", json!("a")),
        ("/steps/1/frame", json!(11)),
        ("/offsets", json!([-1, 0, 2])),
        ("/runs/2/report/period", json!(58)),
    ] {
        let mut data = grid();
        *data.pointer_mut(path).unwrap_or_else(|| panic!("{path}")) = value;
        bad(&data);
    }
    let mut joint = grid();
    joint["runs"][2]["report"]["endaxisData"] = json!("a".repeat(64));
    let error = bad(&joint);
    assert!(error.contains("runs[2] deltas=[-1, 1]"), "{error}");
    assert!(error.contains("endaxisData"));
    let mut single = batch();
    single["base"]["endaxisData"] = json!("b".repeat(64));
    let error = bad(&single);
    assert!(error.contains("runs[0] delta=-2"), "{error}");
    assert!(error.contains("endaxisData"));
}

#[test]
fn an_offset_can_identify_the_planned_input_without_guessing_from_order() {
    let mut evidence = batch();
    let args = ["endaxis", "--report", "-"];
    let old = parse(command("tolerance", &args, Some(&evidence)));
    assert_eq!(old["steps"][0]["input"], Value::Null);
    let input = json!({"operator":"unit","action":"comboSkill","skillKey":"unit_combo"});
    evidence["samples"][0]["input"] = input.clone();
    let compact = parse(command("tolerance", &args, Some(&evidence)));
    assert_eq!(compact["steps"][0]["input"], input);
    let pretty = command(
        "tolerance",
        &["endaxis", "--report", "-", "--pretty"],
        Some(&evidence),
    );
    assert!(pretty.stdout.split(|&b| b == b'\n').count() > 10);
    assert_eq!(parse(pretty), compact);
}

#[test]
fn offline_limits_can_be_changed_without_new_battle_runs() {
    let evidence = batch();
    let check = |min| {
        parse(command(
            "tolerance",
            &["endaxis", "--report", "-", "--min-combos", min],
            Some(&evidence),
        ))
    };
    let loose = check("0");
    assert_eq!(loose["ok"], true);
    assert_eq!(loose["testedMargin"], 2);
    assert_eq!(loose["limitingSteps"], json!([]));
    let strict = check("1");
    assert_eq!(strict["ok"], false);
    assert_eq!(strict["baseline"]["ok"], true);
    assert_eq!(strict["testedMargin"], 0);
    let step = &strict["steps"][0];
    assert_eq!(step["passingOffsets"], json!([[-2, -2], [0, 2]]));
    assert_eq!(step["earlyFailure"]["violations"][0]["rounds"], json!([2]));
    assert_eq!(step["earlyFailure"]["delta"], -1);
    let impossible = check("2");
    assert_eq!(impossible["ok"], false);
    assert_eq!(impossible["testedMargin"], Value::Null);
    assert_eq!(impossible["steps"], json!([]));
}

#[test]
fn offline_tolerance_requires_complete_consistent_samples_even_when_baseline_fails() {
    let bad = |input: &Value| {
        for min in ["0", "2"] {
            let out = command(
                "tolerance",
                &["endaxis", "--report", "-", "--min-combos", min],
                Some(input),
            );
            assert_eq!(out.status.code(), Some(1));
            assert!(out.stdout.is_empty());
        }
    };
    bad(&report());
    for (path, value) in [
        ("/radius", json!(1)),
        ("/samples/0/runs/2/delta", json!(2)),
        ("/samples/0/runs/2/report/period", json!(61)),
        ("/samples/0/runs/3/report/enemyHp", json!(20000)),
        ("/samples/0/frame", json!(0)),
        ("/samples/0/runs", json!([])),
    ] {
        let mut raw = batch();
        *raw.pointer_mut(path).unwrap() = value;
        bad(&raw);
    }
}

#[test]
fn requiring_target_evidence_preserves_execution_but_cannot_award_a_margin() {
    let args = ["endaxis", "--report", "-", "--require-target-check"];
    let mut raw = report();
    assert_eq!(parse(run(&args[..3], Some(&raw)))["ok"], true);
    let unknown = parse(run(&args, Some(&raw)));
    assert_eq!(unknown["executionOk"], true);
    assert_eq!(unknown["ok"], false);
    assert_eq!(
        unknown["violations"][0]["reason"],
        "target check unavailable"
    );
    let scan = parse(command("tolerance", &args, Some(&batch())));
    assert_eq!(scan["ok"], false);
    assert_eq!(scan["testedMargin"], Value::Null);
    assert_eq!(scan["steps"], json!([]));
    for mode in ["lifecycle", "dummy-hp"] {
        raw["targetCheck"] = json!(mode);
        raw["finalEnemyHp"] = json!(1);
        assert_eq!(parse(run(&args, Some(&raw)))["ok"], true);
    }
}

#[test]
fn old_reports_cannot_claim_a_target_check_and_new_evidence_is_checked() {
    let mut raw = report();
    let review = |r: &Value| run(&["endaxis", "--report", "-"], Some(r));
    assert_eq!(parse(review(&raw))["origin"]["targetCheck"], "unknown");
    raw["targetCheck"] = json!("lifecycle");
    assert!(!review(&raw).status.success());
    raw["finalEnemyHp"] = json!(0);
    assert!(!review(&raw).status.success());
    raw["ok"] = json!(false);
    raw["problems"] = json!([{"event":"EnemyLifecycleChanged","reason":"death","frame":7}]);
    let r = parse(review(&raw));
    assert_eq!(r["origin"]["targetCheck"], "lifecycle");
    assert_eq!(r["ok"], false);
    assert_eq!(r["firstProblem"]["frame"], 7);
    raw["finalEnemyHp"] = json!(5500);
    raw["targetCheck"] = json!("invented");
    assert!(!review(&raw).status.success());
}

#[test]
fn standard_guide_and_backend_routing_are_explicit() {
    let guide = command("guide", &[], None);
    assert!(guide.status.success());
    assert_eq!(
        guide.stdout,
        include_bytes!("../../../skills/xaihi/rotation.md").as_slice()
    );
    let native = command("review", &["native", "--help"], None);
    assert_eq!(native.status.success(), cfg!(feature = "lab"));
    assert_eq!(
        command("simulate", &["--help"], None).status.success(),
        cfg!(feature = "lab")
    );
    assert_eq!(
        command("lab-guide", &[], None).status.success(),
        cfg!(feature = "lab")
    );
    let axis = run(&["endaxis", "--report", "fixtures/axis/chain-ok.xai"], None);
    assert!(!axis.status.success());
    assert!(axis.stdout.is_empty());
}
