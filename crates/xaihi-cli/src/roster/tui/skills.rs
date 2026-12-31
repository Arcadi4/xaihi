//! Each action has its own clock. Natural end, permitted follow-up and
//! cooldown are independent. None are derived from hit or buff timestamps.
use super::{Item, Roster, sheet};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use xaihi_pack::xaip::XaipPackSource;

#[derive(PartialEq)]
pub(super) struct Skill {
    pub title: String,
    pub basic: bool,
    pub branches: Vec<Branch>,
}

#[derive(PartialEq)]
pub(super) struct Branch {
    pub id: String,
    pub label: String,
    pub cost: Option<String>,
    pub stage: Option<u32>,
    pub duration: Option<u32>,
    pub cooldown: Option<f64>,
    pub windows: Vec<(u32, u32, String)>,
}

fn number(value: &Value) -> Option<u32> {
    value.as_u64()?.try_into().ok()
}

fn ids(skill: &Value) -> impl Iterator<Item = &str> {
    skill["ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

// Some ultimate groups include their own normal attacks. The parent group
// alone would label every transition to those attacks as another ultimate.
fn enhanced_attack(suffix: &str) -> Option<&str> {
    suffix
        .strip_prefix("attack")
        .and_then(|s| s.strip_suffix("_ult"))
        .or_else(|| suffix.strip_prefix("ult_attack"))
        .filter(|n| n.starts_with(|c: char| c.is_ascii_digit()))
}

fn label(id: &str, index: usize, basic: bool) -> String {
    let suffix = id.splitn(4, '_').nth(3).unwrap_or(id);
    match suffix {
        "power_attack" | "powerattack" => "处决".into(),
        "plunging_attack_end" => "下落攻击".into(),
        _ if id.ends_with("_skill_ult") || id.ends_with("_skill_during_ult") => "终结技期间".into(),
        _ if id.ends_with("_ultimate_skill") => "开启终结技".into(),
        _ if id.ends_with("_skill") => "常态".into(),
        _ if basic => format!("普攻分支 {}", index + 1),
        _ => format!("分支 {}", index + 1),
    }
}

// Only a closed attack route establishes the last stage. Missing motion
// data can truncate a chain at any point. Never infer a hit from this label.
fn resets_to(data: &Value, first: &str) -> bool {
    let mut next = data["events"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["action"] == "ComboCacheAction")
        .flat_map(|e| e["mappingDataList"].as_array().into_iter().flatten())
        .filter(|m| m["cmdType"] == "Attack");
    next.next().is_some_and(|m| m["skillId"] == first) && next.next().is_none()
}

fn transitions(
    data: &Value,
    targets: &BTreeMap<&str, usize>,
    steps: &[Value],
    segment: Option<usize>,
    titles: &[String],
    enhanced: &BTreeMap<&str, String>,
) -> Vec<(u32, u32, String)> {
    if let Some(i) = segment {
        // The verified chain already intersected the cache and allow windows.
        let w = &steps[i]["nextWindow"];
        if let (Some(a), Some(b)) = (number(&w[0]), number(&w[1]))
            && a < b
            && i + 1 < steps.len()
        {
            return vec![(a, b, titles[i + 1].clone())];
        }
    }
    let mut windows = BTreeSet::new();
    for e in data["events"].as_array().into_iter().flatten() {
        if e["action"] != "AllowNextSkillAction"
            || e["onlyExecuteWhenSourceIsGuard"] == true
            || e["onlyExecuteWhenSourceIsMainChar"] == true
        {
            continue;
        }
        let (Some(a), Some(b)) = (number(&e["start"]), number(&e["end"])) else {
            continue;
        };
        if a >= b {
            continue;
        }
        let allowed = e["allowedSkillIdList"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        let names = allowed
            .filter_map(|id| {
                if segment.is_some() {
                    return steps
                        .iter()
                        .position(|s| s["id"] == id)
                        .map(|n| titles[n].clone());
                }
                let kind = *targets.get(id)?;
                let suffix = id.splitn(4, '_').nth(3).unwrap_or(id);
                if enhanced_attack(suffix).is_some() {
                    return Some(
                        enhanced
                            .get(id)
                            .cloned()
                            .unwrap_or_else(|| "强化普攻".into()),
                    );
                }
                if suffix.starts_with("floating_attack") {
                    return Some("浮空普攻".into());
                }
                if kind == 0
                    && (id.contains("power_attack")
                        || id.contains("plunging_attack")
                        || id.ends_with("_powerattack"))
                {
                    return None;
                }
                Some(sheet::ACTIONS.get(kind)?.to_string())
            })
            .collect::<BTreeSet<_>>();
        if !names.is_empty() {
            windows.insert((a, b, names.into_iter().collect::<Vec<_>>().join("、")));
        }
    }
    windows.into_iter().collect()
}

fn describe(
    skill: &Value,
    targets: &BTreeMap<&str, usize>,
    source: Option<&XaipPackSource>,
) -> Option<Skill> {
    let kind = skill["type"].as_u64()? as usize;
    let title = format!(
        "{}   {}",
        sheet::ACTIONS.get(kind)?,
        skill["name"].as_str()?
    );
    let basic = kind == 0;
    let steps = skill["basicSequence"]["steps"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let mut entries = ids(skill).enumerate().collect::<Vec<_>>();
    let aligned = skill["stats"]
        .as_array()
        .is_some_and(|s| s.len() == entries.len());
    entries.sort_by_key(|(_, id)| {
        steps
            .iter()
            .position(|s| s["id"] == *id)
            .unwrap_or(usize::MAX)
    });
    let mut titles = (1..=steps.len())
        .map(|n| format!("A{n}"))
        .collect::<Vec<_>>();
    if steps.len() > 1
        && let Some(first) = steps[0]["id"].as_str()
        && let Some(last) = steps[steps.len() - 1]["id"].as_str()
        && resets_to(&skill["motionById"][last], first)
    {
        titles[steps.len() - 1] = "重击".into();
    }
    let enhanced_first =
        ids(skill).find(|id| enhanced_attack(id.splitn(4, '_').nth(3).unwrap_or("")) == Some("1"));
    let enhanced = ids(skill)
        .filter_map(|id| {
            let n = enhanced_attack(id.splitn(4, '_').nth(3)?)?;
            let name = if enhanced_first
                .is_some_and(|first| first != id && resets_to(&skill["motionById"][id], first))
            {
                "强化重击".into()
            } else {
                format!("强化 A{n}")
            };
            Some((id, name))
        })
        .collect::<BTreeMap<_, _>>();
    let mut branches = vec![];
    for (i, id) in entries {
        let segment = steps.iter().position(|s| s["id"] == id);
        let label = segment
            .map(|n| titles[n].clone())
            .or_else(|| enhanced.get(id).cloned())
            .unwrap_or_else(|| label(id, i, basic));
        let mut data = &skill["motionById"][id];
        // Existing XAIP snapshots can carry the same fields in their evidence catalog.
        let fallback;
        if data.is_null()
            && let Some(db) = source
            && let Ok(text) = db.evidence(&format!("skill/{id}"))
        {
            fallback = serde_json::from_str::<Value>(&text).unwrap_or_default();
            data = &fallback;
        }
        let duration = number(&data["durationFrame"]).filter(|&v| v > 0);
        let cooldown = skill["stats"][i]["coolDown"]
            .as_f64()
            .filter(|s| aligned && *s >= 0.);
        let stat = &skill["stats"][i];
        let cost = stat["costValue"]
            .as_f64()
            .filter(|v| aligned && *v > 0.)
            .and_then(|v| match stat["costType"].as_u64()? {
                1 => Some(format!("技力 {v}")),
                0 => Some(format!("能量 {v}")),
                _ => None,
            });
        let windows = transitions(data, targets, steps, segment, &titles, &enhanced);
        branches.push(Branch {
            id: id.into(),
            label,
            stage: segment.map(|n| n as u32 + 1),
            cost,
            duration,
            cooldown,
            windows,
        });
    }
    Some(Skill {
        title,
        basic,
        branches,
    })
}

pub(super) fn operators(roster: &Roster, source: Option<&XaipPackSource>) -> Vec<Item> {
    let mut items = BTreeMap::new();
    for card in &roster.cards {
        let item = items.entry(&card.name).or_insert_with(|| Item {
            label: card.name.clone(),
            source: format!("{}   {} 星", card.element, card.stars),
            ..Default::default()
        });
        let mut skills: Vec<Value> = serde_json::from_str(&card.skills).unwrap_or_default();
        skills.sort_by_key(|s| s["type"].as_u64());
        let targets = skills
            .iter()
            .filter_map(|s| Some((s, s["type"].as_u64()? as usize)))
            .flat_map(|(s, k)| ids(s).map(move |id| (id, k)))
            .collect();
        for entry in skills.iter().filter_map(|s| describe(s, &targets, source)) {
            if let Some(old) = item.details.iter_mut().find(|s| s.title == entry.title) {
                for branch in entry.branches {
                    if !old.branches.contains(&branch) {
                        old.branches.push(branch);
                    }
                }
            } else {
                item.details.push(entry)
            }
        }
    }
    items.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn each_segment_starts_at_zero_and_keeps_its_own_duration() {
        let skill = json!({"name":"测试","type":0,"ids":["a","c","b"],
            "basicSequence":{"steps":[{"id":"a","offset":0,"nextWindow":[15,30]},{"id":"b","offset":22,"nextWindow":[15,36]},{"id":"c","offset":47}]},
            "motionById":{"b":{"durationFrame":320}}});
        let rows = describe(&skill, &BTreeMap::new(), None).unwrap().branches;
        assert_eq!(rows[1].duration, Some(320));
        assert_eq!(rows[1].windows, [(15, 36, "A3".to_string())]);
        assert_eq!(rows[2].duration, None);
    }

    #[test]
    fn cooldown_and_permissions_stay_with_their_branch() {
        let s = json!({"name":"测试","type":3,"ids":["a","b"],"stats":[{"coolDown":18,"costType":1,"costValue":100},{"coolDown":0}],
         "motionById":{"a":{"durationFrame":210,"events":[{"action":"AllowNextSkillAction","start":25,"end":60,"allowedSkillIdList":["c"]},{"action":"DamageAction","start":24,"end":27}]}}});
        let rows = describe(&s, &BTreeMap::from([("c", 1)]), None)
            .unwrap()
            .branches;
        assert_eq!(rows[0].windows, [(25, 60, "战技".to_string())]);
        assert_eq!(rows[0].cost.as_deref(), Some("技力 100"));
        assert_eq!(rows[1].cost, None);
        assert_eq!(rows[0].cooldown, Some(18.));
        assert_eq!(rows[1].cooldown, Some(0.));
        assert_eq!(rows[1].duration, None);
    }

    #[test]
    fn only_a_closed_attack_route_names_the_heavy_stage() {
        let mut skill = json!({"name":"测试","type":0,"ids":["a","b"],
            "basicSequence":{"steps":[{"id":"a","nextWindow":[10,30]},{"id":"b"}]},
            "motionById":{"a":{"durationFrame":100},"b":{"durationFrame":200}}});
        let open = describe(&skill, &BTreeMap::new(), None).unwrap();
        assert_eq!(open.branches[1].label, "A2");
        skill["motionById"]["b"]["events"] = json!([{"action":"ComboCacheAction","mappingDataList":[{"cmdType":"Attack","skillId":"a"}]}]);
        let closed = describe(&skill, &BTreeMap::new(), None).unwrap();
        assert_eq!(closed.branches[1].label, "重击");
        assert_eq!(closed.branches[0].windows[0].2, "重击");
    }
}
