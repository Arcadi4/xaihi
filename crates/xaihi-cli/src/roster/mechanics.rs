//! Diagnostic views use the same records as team export, without loading gear.
use super::{Failure, Groups, Roster};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum Format {
    Text,
    Json,
    Gaps,
}

#[derive(Deserialize, Serialize)]
struct Skill {
    #[serde(rename = "type")]
    kind: u8,
    name: String,
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    stats: Vec<Value>,
    #[serde(default = "stale")]
    gaps: Vec<String>,
    #[serde(flatten)]
    description: Map<String, Value>,
}

fn stale() -> Vec<String> {
    vec!["旧索引缺少结构化说明，请离线重建".into()]
}

pub(super) fn show(
    format: Format,
    roster: &Roster,
    order: &[&str],
    groups: &Groups,
    must: &BTreeSet<&str>,
    combo_only: bool,
) -> Result<(), Failure> {
    let mut operators = Vec::new();
    let mut total = 0;
    let mut issues = Vec::new();
    for &name in order {
        let mut variants = Vec::new();
        for card in &groups[name] {
            let mut skills: Vec<Skill> = serde_json::from_str(&card.skills)
                .map_err(|e| Failure::input(format!("invalid skills for {}: {e}", card.id)))?;
            skills.retain(|s| s.kind == 3 || (!combo_only && s.kind != 0));
            total += skills.len();
            for skill in &skills {
                if !skill.stats.is_empty() && skill.stats.len() != skill.ids.len() {
                    return Err(Failure::input(format!(
                        "技能 ID 与分支数值数量不符 {}",
                        card.id
                    )));
                }
                if !skill.gaps.is_empty() {
                    issues.push(format!(
                        "{name} ({}) · {} · {}",
                        card.id,
                        skill.name,
                        skill.gaps.join("、")
                    ));
                }
            }
            if matches!(format, Format::Json) {
                variants.push(json!({
                    "id": card.id, "stars": card.stars, "element": card.element, "skills": skills
                }));
            }
        }
        operators
            .push(json!({"name": name, "required": must.contains(name), "variants": variants}));
    }
    if matches!(format, Format::Gaps) {
        for issue in &issues {
            println!("{issue}");
        }
        println!(
            "{} · 等级{} · 按档案统计，{}/{total} 个技能组有已识别的缺口。未模拟。",
            roster.version,
            roster.rank,
            issues.len()
        );
    } else {
        let data = json!({"schema": "xaihi.mechanics.v1", "version": roster.version,
                          "rank": roster.rank, "simulated": false, "operators": operators});
        println!("{data}");
    }
    Ok(())
}
