//! Read-only team and rotation previews. Only compile the selected axis, once.
use super::{Item, Page, Roster, replay::Timeline};
use crate::roster::axis;
use serde::Deserialize;
use std::{fs, io, path::Path};

#[derive(Deserialize)]
pub(super) struct Team {
    schema: String,
    main_slot: usize,
    pub(super) members: [Member; 4],
    pub(super) steps: Vec<Step>,
    pub(super) period_frames: Option<u32>,
    pub(super) tip: Option<String>,
    #[serde(skip)]
    pub timeline: Option<Timeline>,
}
#[derive(Deserialize)]
pub(super) struct Member {
    pub(super) name: String,
    pub(super) slot: usize,
    pub(super) potential: Option<u8>,
    pub simulated_potential: Option<u8>,
    pub weapon_potential: Option<u8>,
    pub(super) loadout: Option<[Option<Piece>; 5]>,
}
#[derive(Deserialize)]
pub(super) struct Piece {
    #[serde(default)]
    id: String,
    #[serde(skip)]
    pub suit: Option<(String, String)>,
    pub(super) name: String,
}
#[derive(Deserialize)]
pub(super) struct Step {
    pub(super) slot: usize,
    pub(super) action: String,
    #[serde(default)]
    pub(super) instruction: String,
    at_seconds: Option<f64>,
    #[serde(default)]
    situational: bool,
    wait: Option<Wait>,
    source_line: Option<usize>,
    pub(super) segment: Option<u32>,
    pub skill_id: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wait {
    event: String,
    delay: u32,
    max_delay: u32,
    from_line: Option<usize>,
}

impl Step {
    pub(super) fn time(&self) -> Option<u32> {
        self.at_seconds
            .filter(|v| !self.situational && self.wait.is_none() && v.is_finite() && *v >= 0.)
            .map(|v| (v * f64::from(axis::FPS)).round() as u32)
            .filter(|&v| v < u32::MAX / 2)
    }
}

impl Team {
    pub(super) fn cue(&self, i: usize, frames: bool) -> String {
        let delay = |n: u32| {
            if frames {
                format!("{n}f")
            } else {
                format!("{:.2} 秒", f64::from(n) / f64::from(axis::FPS))
            }
        };
        let step = &self.steps[i];
        if step.situational {
            return "择机".into();
        }
        if let Some(w) = &step.wait {
            let after = match w.event.as_str() {
                "ready" => "等连携亮起".to_string(),
                "hit" => w
                    .from_line
                    .and_then(|n| {
                        self.steps[..i]
                            .iter()
                            .position(|s| s.source_line == Some(n))
                    })
                    .map_or("等指定动作命中".into(), |j| {
                        format!("等第 {} 步命中", j + 1)
                    }),
                _ => "等事件触发".into(),
            };
            return if w.delay != w.max_delay {
                format!("{after}，再等 {} 至 {}", delay(w.delay), delay(w.max_delay))
            } else if w.delay > 0 {
                format!("{after}，再等 {}", delay(w.delay))
            } else {
                after
            };
        }
        step.time().map_or("按顺序".into(), delay)
    }

    fn checked(mut self) -> Option<Self> {
        self.members.sort_by_key(|m| m.slot);
        (self.schema == "xaihi.team.v1"
            && self.main_slot == 1
            && self
                .members
                .iter()
                .enumerate()
                .all(|(i, m)| m.slot == i + 1)
            && self.steps.iter().all(|s| (1..=4).contains(&s.slot)))
        .then_some(self)
    }

    pub(super) fn matches(&self, query: &str) -> bool {
        self.members.iter().any(|m| {
            m.name.contains(query)
                || m.loadout
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|p| p.name.contains(query))
        }) || self
            .steps
            .iter()
            .any(|s| s.action.contains(query) || s.instruction.contains(query))
    }
}

pub(super) fn preview(item: &mut Item, roster: Option<&Roster>, cards: &[Item]) {
    compile(item, roster);
    let Some(team) = &mut item.plan else { return };
    if team.timeline.is_some() {
        return;
    }
    if let Some(roster) = roster {
        for piece in team
            .members
            .iter_mut()
            .filter_map(|m| m.loadout.as_mut())
            .flatten()
            .flatten()
        {
            let Some(facts) = roster
                .gear
                .iter()
                .find(|g| g.id == piece.id)
                .and_then(|g| g.facts.as_ref())
            else {
                continue;
            };
            if let Some(id) = &facts.suit
                && let Some(b) = facts
                    .bonuses
                    .iter()
                    .find(|b| b.id == *id && !b.name.is_empty())
            {
                piece.suit = Some((id.clone(), b.name.clone()));
            }
        }
    }
    team.timeline = Some(Timeline::plan(team, cards));
}

fn compile(item: &mut Item, roster: Option<&Roster>) {
    if item.report.is_some() || item.plan.is_some() || !item.error.is_empty() {
        return;
    }
    let result = roster
        .ok_or_else(|| "请先用 xaihi init 准备图鉴".to_string())
        .and_then(|r| axis::preview(&item.source, r))
        .and_then(|v| serde_json::from_value::<Team>(v).map_err(|e| e.to_string()));
    match result {
        Ok(t) => {
            item.plan = t.checked();
            if item.plan.is_none() {
                item.error = "无法识别编队".into()
            }
        }
        Err(e) => item.error = e,
    }
}

fn load(path: &Path, page: Page) -> Option<Item> {
    let text = fs::read_to_string(path).ok()?;
    let mut item = Item {
        label: path.file_name()?.to_str()?.into(),
        location: path.display().to_string(),
        ..Default::default()
    };
    if path.extension()? == "axis" {
        item.source = text;
    } else {
        if let Ok(team) = serde_json::from_str::<Team>(&text) {
            item.plan = Some(team.checked()?);
        } else if page == Page::Axes {
            item.report = Some(Box::new(super::replay::Report::read(&text)?));
        } else {
            return None;
        }
    }
    Some(item)
}

pub(super) fn list(page: Page) -> io::Result<Vec<Item>> {
    let mut items = Vec::new();
    for root in [Path::new("."), Path::new(".xaihi/exports")] {
        if !root.try_exists()? || root.is_symlink() {
            continue;
        }
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let path = entry.path();
            let ext = path.extension().and_then(|s| s.to_str());
            if matches!(ext, Some("json" | "axis"))
                && entry.file_type()?.is_file()
                && entry.metadata()?.len()
                    <= (if page == Page::Axes && ext == Some("json") {
                        32
                    } else {
                        2
                    }) * 1024
                        * 1024
                && let Some(item) = load(&path, page)
                && (page == Page::Teams
                    || item.report.is_some()
                    || ext == Some("axis")
                    || item.plan.as_ref().is_some_and(|p| !p.steps.is_empty()))
            {
                items.push(item);
            }
        }
    }
    items.sort_by(|a, b| a.label.cmp(&b.label));
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn waits_are_relative_to_the_correct_action_not_absolute_timestamps() {
        let sheet:Team=serde_json::from_value(json!({
            "schema":"xaihi.team.v1","main_slot":1,
            "members":[{"slot":1,"name":"甲"},{"slot":2,"name":"乙"},{"slot":3,"name":"丙"},{"slot":4,"name":"丁"}],
            "steps":[
                {"slot":2,"action":"战技","at_seconds":1.5,"source_line":8},
                {"slot":1,"action":"连携","wait":{"event":"ready","delay":30,"maxDelay":33}},
                {"slot":3,"action":"连携","wait":{"event":"hit","fromLine":8,"delay":15,"maxDelay":15}},
                {"slot":4,"action":"连携","situational":true}
            ]})).unwrap();
        assert_eq!(sheet.cue(0, false), "1.50 秒");
        assert_eq!(sheet.cue(1, false), "等连携亮起，再等 1.00 秒 至 1.10 秒");
        assert_eq!(sheet.cue(2, false), "等第 1 步命中，再等 0.50 秒");
        assert_eq!(sheet.cue(1, true), "等连携亮起，再等 30f 至 33f");
        assert_eq!(sheet.cue(3, false), "择机");
    }
}
