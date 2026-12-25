//! Evaluate isolated source predicates under explicit facts. No combat state changes.
use crate::PackError;
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Facts {
    #[serde(rename = "Source")]
    source: Option<bool>,
    #[serde(rename = "Owner")]
    owner: Option<bool>,
    counts: BTreeMap<String, u32>,
    values: BTreeMap<String, f64>,
}

#[derive(Deserialize)]
struct Operand {
    value: Option<f64>,
    key: Option<String>,
}

impl Operand {
    fn read(&self, facts: &Facts) -> Option<f64> {
        match (&self.key, self.value) {
            (Some(key), None) if !key.is_empty() => facts.values.get(key).copied(),
            (None, value) => value,
            _ => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Test {
    Main {
        role: String,
    },
    Count {
        compare: String,
        minimum: u32,
    },
    Float {
        compare: String,
        left: Operand,
        right: Operand,
    },
}

fn compare(op: &str, left: f64, right: f64) -> Option<bool> {
    Some(match op {
        "GE" => left >= right,
        "GT" => left > right,
        "LE" => left <= right,
        "LT" => left < right,
        "Equals" => left == right,
        _ => return None,
    })
}

impl Test {
    fn evaluate(&self, id: &str, facts: &Facts) -> Option<bool> {
        match self {
            Self::Main { role } => match role.as_str() {
                "Source" => facts.source,
                "Owner" => facts.owner,
                _ => None,
            },
            Self::Count {
                compare: op,
                minimum,
            } => compare(op, f64::from(*facts.counts.get(id)?), f64::from(*minimum)),
            Self::Float {
                compare: op,
                left,
                right,
            } => compare(op, left.read(facts)?, right.read(facts)?),
        }
    }
}

#[derive(Deserialize)]
struct Evidence {
    branches: Vec<Branch>,
}

#[derive(Deserialize)]
struct Branch {
    id: String,
    frame: i64,
    test: Option<Test>,
    yes: Vec<String>,
    no: Vec<String>,
}

pub fn preview(record: &str, input: &str) -> Result<String, PackError> {
    let facts: Facts =
        serde_json::from_str(input).map_err(|e| PackError::new(format!("invalid --facts: {e}")))?;
    let evidence: Evidence = serde_json::from_str(record).map_err(|e| {
        PackError::new(format!(
            "expected inspected skill/ID or buff/ID with branches: {e}"
        ))
    })?;
    let mut rows = Vec::new();
    for branch in evidence.branches {
        let decision = branch
            .test
            .and_then(|test| test.evaluate(&branch.id, &facts));
        let actions = decision.map(|yes| if yes { branch.yes } else { branch.no });
        rows.push(
            json!({"id": branch.id, "frame": branch.frame, "result": decision, "actions": actions}),
        );
    }
    Ok(json!({"evidenceOnly": true, "branches":rows}).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    const INPUT: &str = r#"{"branches":[
        {"id":"1:1","frame":0,"test":{"op":"main","role":"Owner"},"yes":["X"],"no":["Y"]},
        {"id":"1:2","frame":2,"test":{"op":"count","compare":"GE","minimum":1},"yes":[],"no":[]},
        {"id":"1:3","frame":3,"test":{"op":"float","compare":"LT","left":{"key":"n"},"right":{"value":3}},"yes":[],"no":[]},
        {"id":"1:4","frame":4,"test":null,"yes":[],"no":["Z"]}
    ]}"#;

    #[test]
    fn explicit_facts_select_only_known_branches() {
        let out = preview(
            INPUT,
            r#"{"Owner":false,"counts":{"1:2":1},"values":{"n":2}}"#,
        )
        .unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        let rows = &v["branches"];
        assert_eq!(rows[0]["actions"], json!(["Y"]));
        assert_eq!(rows[1]["result"], true);
        assert_eq!(rows[2]["result"], true);
        assert!(rows[3]["actions"].is_null());
    }

    #[test]
    fn missing_inputs_are_not_false() {
        let out = preview(INPUT, r#"{"Source":true}"#).unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert!(
            v["branches"]
                .as_array()
                .unwrap()
                .iter()
                .all(|row| row["result"].is_null())
        );
        assert!(preview(INPUT, r#"{"counts":{"1:2":-1}}"#).is_err());
        assert!(preview(INPUT, r#"{"typo":false}"#).is_err());
    }
}
