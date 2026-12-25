use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn run(args: &[&str], input: Option<&Value>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xaihi"));
    cmd.current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .arg("review")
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
