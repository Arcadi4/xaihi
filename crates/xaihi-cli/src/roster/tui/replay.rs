//! The full run report carries absolute receipt frames. Only link a consumed
//! window to a cast when owner, actual skill and start frame all match.
use super::{Item, library::Team};
use serde::Deserialize;
use std::collections::BTreeMap;
#[derive(Deserialize)]
pub(super) struct Report {
    schema: String,
    backend: String,
    fps: u32,
    pub period: u32,
    pub cycles: u32,
    pub ok: bool,
    pub axis: Axis,
}
#[derive(Deserialize)]
pub(super) struct Axis {
    pub timeline: Option<Timeline>,
    pub observations: Observations,
    #[serde(rename = "endaxisProject")]
    pub project: Option<String>,
    trace: Option<Trace>,
    #[serde(default, rename = "skippedLines")]
    pub skipped_lines: Vec<u32>,
}
#[derive(Deserialize)]
struct Trace {
    id: String,
    #[serde(default, rename = "receiptsMatched")]
    matched: bool,
    #[serde(default)]
    combos: Vec<ComboCall>,
}
#[derive(Deserialize)]
struct ComboCall {
    passed: bool,
    window: Option<Window>,
}
#[derive(Deserialize)]
pub(super) struct Observations {
    pub windows: Vec<Window>,
}
#[derive(Deserialize)]
pub(super) struct Timeline {
    pub actors: [Actor; 4],
    pub casts: Vec<Cast>,
}
#[derive(Deserialize)]
pub(super) struct Actor {
    pub name: String,
    pub track: String,
    pub potential: Option<u8>,
}
#[derive(Deserialize, Default)]
pub(super) struct Cast {
    id: Option<String>,
    pub actor: String,
    pub action: String,
    #[serde(rename = "basicStage")]
    pub stage: Option<u32>,
    pub round: u32,
    pub line: u32,
    pub track: Option<String>,
    pub skill: Option<String>,
    pub input: Option<u32>,
    pub accepted: Option<bool>,
    pub start: Option<u32>,
    pub end: Option<u32>,
    #[serde(default)]
    pub interrupted: bool,
    pub hits: Vec<u32>,
    #[serde(default, rename = "heavyHits")]
    heavy_hits: Vec<u32>,
    pub boundary: Option<u32>,
    #[serde(default)]
    pub followups: Vec<FollowUp>,
}
#[derive(Deserialize)]
pub(super) struct FollowUp {
    pub first: u32,
    pub last: u32,
    pub actions: Vec<String>,
}
#[derive(Deserialize)]
pub(super) struct Window {
    sequence: Option<u32>,
    id: Option<u32>,
    #[serde(rename = "clearedBy")]
    cleared_by: Option<u32>,
    #[serde(skip)]
    pub earlier: Vec<u32>,
    #[serde(skip)]
    pub repeated: bool,
    #[serde(rename = "sourceId")]
    pub track: String,
    pub skill: String,
    pub opened: u32,
    #[serde(rename = "consumedSkill")]
    consumed_skill: Option<String>,
    pub consumed: Option<u32>,
    pub expired: Option<u32>,
    pub cleared: Option<u32>,
}

pub(super) struct Opening<'a> {
    pub frame: u32,
    pub targets: Vec<&'a str>,
    pub source: Option<&'a Cast>,
    pub confirmed: bool,
}

impl Opening<'_> {
    pub fn text(&self) -> String {
        let targets = self.targets.join("、");
        let Some(c) = self.source else {
            return format!("{targets}连携亮起");
        };
        let hit = if c.hits.contains(&self.frame) {
            "命中"
        } else {
            ""
        };
        let source = format!("{}{}{hit}", c.actor, c.label_at(self.frame));
        if self.confirmed {
            format!("{source}   →   触发{targets}连携")
        } else {
            format!("{source}   ·   同帧{targets}连携亮起")
        }
    }
}

impl Trace {
    fn confirms(&self, w: &Window) -> bool {
        w.sequence.is_some()
            && self.combos.iter().any(|call| {
                call.passed
                    && call.window.as_ref().is_some_and(|v| {
                        v.sequence == w.sequence
                            && v.opened == w.opened
                            && v.track == w.track
                            && v.skill == w.skill
                    })
            })
    }
}

impl Report {
    pub fn read(text: &str) -> Option<Self> {
        let mut r: Self = serde_json::from_str(text).ok()?;
        // Endaxis consumes the latest window and clears the older ones in
        // one press. Group only explicit links for the same operator and skill.
        let mut cleared = BTreeMap::new();
        let windows = &mut r.axis.observations.windows;
        for (i, w) in windows.iter().enumerate() {
            if let (Some(id), Some(stop)) = (w.cleared_by, w.cleared) {
                cleared
                    .entry((id, stop, w.track.clone(), w.skill.clone()))
                    .or_insert_with(Vec::new)
                    .push((w.opened, i));
            }
        }
        for i in 0..windows.len() {
            let w = &windows[i];
            if let (Some(id), Some(stop)) = (w.id, w.consumed)
                && let Some(mut earlier) =
                    cleared.remove(&(id, stop, w.track.clone(), w.skill.clone()))
            {
                earlier.retain(|&(f, _)| f <= w.opened);
                earlier.sort_unstable();
                for &(_, j) in earlier.iter().skip(1) {
                    windows[j].repeated = true;
                }
                windows[i].repeated = !earlier.is_empty();
                windows[i].earlier = earlier.into_iter().map(|(f, _)| f).collect();
            }
        }
        (r.schema == "xaihi.endaxis.loop.v1"
            && r.backend == "endaxis"
            && r.fps == 30
            && r.period > 0
            && r.cycles > 0
            && r.period.checked_mul(r.cycles)? <= 18000)
            .then_some(r)
    }
    pub fn window(&self, cast: &Cast) -> Option<&Window> {
        if cast.action != "连携" || cast.accepted == Some(false) {
            return None;
        }
        let start = cast.start?;
        let mut windows = self.axis.observations.windows.iter().filter(|w| {
            w.consumed == Some(start)
                && cast.track.as_ref() == Some(&w.track)
                && cast.skill.as_ref() == Some(w.consumed_skill.as_ref().unwrap_or(&w.skill))
        });
        let one = windows.next()?;
        windows.next().is_none().then_some(one)
    }
    // Only a matched diagnostic call establishes causality. A coincident hit
    // can be shown alongside an opening, but must not be labelled its cause.
    pub fn openings(&self, left: u32, right: u32) -> Vec<Opening<'_>> {
        let Some(t) = &self.axis.timeline else {
            return vec![];
        };
        let trace = self.axis.trace.as_ref().filter(|tr| tr.matched);
        let in_view = left..right;
        let mut coincident = BTreeMap::new();
        let traced = trace.and_then(|tr| t.casts.iter().find(|c| c.id.as_ref() == Some(&tr.id)));
        for c in &t.casts {
            for &f in &c.hits {
                if in_view.contains(&f) {
                    let only = coincident.entry(f).or_insert(Some(c));
                    if only.is_some_and(|prev| !std::ptr::eq(prev, c)) {
                        *only = None;
                    }
                }
            }
        }
        let mut groups = BTreeMap::new();
        for w in &self.axis.observations.windows {
            if !in_view.contains(&w.opened) {
                continue;
            }
            let Some(actor) = t.actors.iter().find(|a| a.track == w.track) else {
                continue;
            };
            let confirmed = traced.is_some() && trace.is_some_and(|tr| tr.confirms(w));
            let group = groups.entry((w.opened, !confirmed)).or_insert_with(|| {
                let source = if confirmed {
                    traced
                } else {
                    coincident.get(&w.opened).copied().flatten()
                };
                Opening {
                    frame: w.opened,
                    targets: vec![],
                    source,
                    confirmed,
                }
            });
            if !group.targets.contains(&actor.name.as_str()) {
                group.targets.push(&actor.name);
            }
        }
        groups.into_values().collect()
    }
}

impl Cast {
    // The receipt is published at the end of a frame, after input processing.
    pub fn next_input(&self) -> Option<u32> {
        self.boundary?.checked_add(1)
    }
    pub fn label(&self) -> &str {
        if self.action == "普攻" && !self.heavy_hits.is_empty() {
            "重击"
        } else {
            &self.action
        }
    }

    pub fn title(&self) -> String {
        match (self.label(), self.stage) {
            ("普攻", Some(n)) if n > 0 => format!("A{n}"),
            (label, _) => label.into(),
        }
    }

    pub fn key_hits(&self) -> &[u32] {
        if self.action == "普攻" {
            &self.heavy_hits
        } else {
            &self.hits
        }
    }

    pub fn label_at(&self, f: u32) -> &str {
        if self.action == "普攻" && self.heavy_hits.contains(&f) {
            "重击"
        } else {
            &self.action
        }
    }

    pub fn time(&self) -> Option<u32> {
        self.input
            .or(self.start)
            .or_else(|| self.hits.first().copied())
    }
}

// Share the time scale and selection logic without manufacturing a report
// (or any receipts) for an unplayed plan.
pub(super) struct Scene<'a> {
    pub period: u32,
    pub cycles: u32,
    pub timeline: &'a Timeline,
    pub report: Option<&'a Report>,
    pub plan: Option<&'a Team>,
}

impl Item {
    pub fn scene(&self) -> Option<Scene<'_>> {
        if let Some(r) = &self.report {
            return r.scene();
        }
        let team = self.plan.as_ref()?;
        let timeline = team.timeline.as_ref()?;
        let last = timeline.casts.iter().filter_map(|c| c.input).max()?;
        Some(Scene {
            period: team
                .period_frames
                .unwrap_or(0)
                .max(last + 1)
                .min(u32::MAX / 2),
            cycles: 1,
            timeline,
            report: None,
            plan: Some(team),
        })
    }
}
impl Report {
    pub fn scene(&self) -> Option<Scene<'_>> {
        Some(Scene {
            period: self.period,
            cycles: self.cycles,
            timeline: self.axis.timeline.as_ref()?,
            report: Some(self),
            plan: None,
        })
    }
}

impl Timeline {
    pub fn plan(team: &Team, cards: &[Item]) -> Self {
        let actors = team.members.each_ref().map(|m| Actor {
            name: m.name.clone(),
            track: String::new(),
            potential: m.potential,
        });
        let casts = team
            .steps
            .iter()
            .enumerate()
            .map(|(i, step)| {
                let actor = &actors[step.slot - 1];
                let mut action = step.action.clone();
                let mut stage = step.segment;
                if action == "普攻"
                    && let Some(card) = cards.iter().find(|c| c.label == actor.name)
                    && let Some(branch) = card
                        .details
                        .iter()
                        .filter(|s| s.basic)
                        .flat_map(|s| &s.branches)
                        .find(|b| {
                            step.skill_id
                                .as_ref()
                                .map_or(stage.is_some() && stage == b.stage, |id| id == &b.id)
                        })
                {
                    stage = branch.stage;
                    if branch.label == "重击" {
                        action = branch.label.clone();
                    }
                }
                Cast {
                    actor: actor.name.clone(),
                    action,
                    stage,
                    input: step.time(),
                    round: 1,
                    line: i as u32 + 1,
                    ..Default::default()
                }
            })
            .collect();
        Self { actors, casts }
    }
}

impl Scene<'_> {
    pub fn casts(&self, round: u32) -> Vec<&Cast> {
        let mut casts = self
            .timeline
            .casts
            .iter()
            .filter(|c| c.round == round)
            .collect::<Vec<_>>();
        // Preserve the author's step order including unresolved actions.
        if self.report.is_some() {
            casts.sort_by_key(|c| c.time());
        }
        casts
    }
}

pub(super) struct Viewport {
    pub left: u32,
    pub span: u32,
    pub inspect: bool,
    pinned: Option<usize>,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            left: 0,
            span: 180,
            inspect: false,
            pinned: None,
        }
    }
}

impl Viewport {
    pub fn width(&self, r: &Scene<'_>) -> u32 {
        self.span.min(r.period)
    }
    fn center(&mut self, at: u32, r: &Scene<'_>) {
        let span = self.width(r);
        self.left = at.saturating_sub(span / 2).min(r.period - span);
    }

    // The highlighted input and the Enter target must be identical.
    pub fn focus(&self, casts: &[&Cast], base: u32, width: u32) -> Option<usize> {
        let left = base + self.left;
        let mid = left + width / 2;
        let visible = left..left + width;
        if let Some(i) = self.pinned
            && i < casts.len()
        {
            return Some(i);
        }
        casts
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let distance = c
                    .input
                    .filter(|f| visible.contains(f))
                    .map(|f| f.abs_diff(mid))?;
                Some((distance, i))
            })
            .min()
            .map(|(_, i)| i)
    }

    pub fn navigate(
        &mut self,
        key: crossterm::event::KeyCode,
        r: &Scene<'_>,
        round: &mut u32,
        selected: &mut usize,
    ) -> bool {
        use crossterm::event::KeyCode::*;
        let width = self.width(r);
        let shift = (width / 2).max(1);
        let base = *round * r.period;
        match key {
            Char(',' | '.' | '<' | '>') if !self.inspect => {
                let casts = r.casts(*round + 1);
                let back = matches!(key, Char(',' | '<'));
                let current = self.focus(&casts, base, width);
                let indexes = casts
                    .iter()
                    .enumerate()
                    .filter_map(|(i, c)| c.input.map(|time| (i, time)));
                let next = if back {
                    indexes
                        .rev()
                        .find(|&(i, t)| current.map_or(t < base + self.left, |j| i < j))
                } else {
                    indexes
                        .into_iter()
                        .find(|&(i, t)| current.map_or(t >= base + self.left + width, |j| i > j))
                };
                if let Some((i, t)) = next {
                    self.pinned = Some(i);
                    if !(base + self.left..base + self.left + width).contains(&t) {
                        self.center(t.saturating_sub(base), r);
                    }
                }
            }
            Char('[' | ']') => {
                self.pinned = None;
                *round = (*round + if key == Char('[') { r.cycles - 1 } else { 1 }) % r.cycles;
                self.inspect = false;
            }
            Left | Right | Home | End => {
                self.pinned = None;
                self.left = match key {
                    Home => 0,
                    End => r.period - width,
                    Left => self.left.saturating_sub(shift),
                    _ => (self.left + shift).min(r.period - width),
                };
                self.inspect = false;
            }
            Char('+' | '=' | '-' | '0') => {
                let mut center = self.left + width / 2;
                if let Some(i) = self.pinned
                    && let Some(time) = r.casts(*round + 1).get(i).and_then(|c| c.time())
                {
                    center = time.saturating_sub(base);
                }
                self.span = match key {
                    Char('0') => r.period,
                    Char('-') => (width * 2).min(r.period),
                    _ => (width / 2).max(10).min(r.period),
                };
                self.center(center, r);
                self.inspect = false;
            }
            Esc | Enter if self.inspect => {
                self.inspect = false;
                if r.plan.is_some() && r.casts(1).get(*selected).is_some_and(|c| c.input.is_none())
                {
                    self.pinned = None;
                }
            }
            Enter => {
                let casts = r.casts(*round + 1);
                self.pinned = self.focus(&casts, base, width);
                *selected = self.pinned.unwrap_or(casts.len());
                self.inspect = true;
            }
            Up | Down if self.inspect => {
                let casts = r.casts(*round + 1);
                if !casts.is_empty() {
                    *selected = if key == Up {
                        (*selected + casts.len() - 1) % casts.len()
                    } else if *selected >= casts.len() {
                        0
                    } else {
                        (*selected + 1) % casts.len()
                    };
                    self.pinned = Some(*selected);
                    if let Some(t) = casts[*selected].time() {
                        self.center(t.saturating_sub(base), r);
                    }
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enter_follows_highlight_and_escape_keeps_it() {
        use crossterm::event::KeyCode::*;
        let r = Report::read(r#"{"schema":"xaihi.endaxis.loop.v1","backend":"endaxis","fps":30,"period":600,"cycles":1,"ok":true,"axis":{"observations":{"windows":[]},"timeline":{"actors":[{"track":"a","name":"甲"},{"track":"b","name":"乙"},{"track":"c","name":"丙"},{"track":"d","name":"丁"}],"casts":[
            {"actor":"甲","action":"普攻","input":20,"hits":[90],"round":1,"line":1},
            {"actor":"甲","action":"连携","input":80,"hits":[99],"round":1,"line":2},
            {"actor":"乙","action":"连携","input":160,"hits":[180],"round":1,"line":3},
            {"actor":"丁","action":"战技","input":410,"hits":[],"round":1,"line":4}
        ]}}}"#).unwrap();
        let r = r.scene().unwrap();
        let mut v = Viewport::default();
        let (mut round, mut selected) = (0, 0);
        let casts = r.casts(1);
        assert_eq!(v.focus(&casts, 0, 180), Some(1));
        for key in [Char('.'), Enter, Esc, Enter] {
            v.navigate(key, &r, &mut round, &mut selected);
            assert_eq!(v.focus(&casts, 0, 180), Some(2));
        }
        assert!(v.inspect && selected == 2);
        for key in [Up, Esc, Char(','), Enter] {
            v.navigate(key, &r, &mut round, &mut selected);
        }
        assert_eq!(selected, 0);
        for key in [Esc, End, Char(','), Enter] {
            v.navigate(key, &r, &mut round, &mut selected);
        }
        assert_eq!(selected, 3);
    }
    #[test]
    fn zoom_and_pan_are_bounded_and_keep_local_time() {
        use crossterm::event::KeyCode::*;
        let r=Report::read(r#"{"schema":"xaihi.endaxis.loop.v1","backend":"endaxis","fps":30,"period":600,"cycles":2,"ok":true,"axis":{"observations":{"windows":[]},"timeline":{"actors":[{"track":"a","name":"甲"},{"track":"b","name":"乙"},{"track":"c","name":"丙"},{"track":"d","name":"丁"}],"casts":[]}}}"#).unwrap();
        let r = r.scene().unwrap();
        let mut view = Viewport::default();
        let (mut round, mut selected) = (0, 0);
        for key in [Right, Char('+'), Char(']')] {
            view.navigate(key, &r, &mut round, &mut selected);
        }
        assert_eq!((round, view.left, view.span), (1, 135, 90));
        for _ in 0..30 {
            view.navigate(Right, &r, &mut round, &mut selected);
        }
        assert_eq!(view.left, 510);
        view.navigate(Char('0'), &r, &mut round, &mut selected);
        assert_eq!((view.left, view.span), (0, 600));
    }

    #[test]
    fn cleared_or_expired_is_not_consumed() {
        let r=Report::read(r#"{"schema":"xaihi.endaxis.loop.v1","backend":"endaxis","fps":30,"period":600,"cycles":1,"ok":true,"axis":{"observations":{"windows":[
        {"sourceId":"a","skill":"q","opened":20,"cleared":50},
        {"sourceId":"a","skill":"q","opened":40,"consumed":50},
        {"sourceId":"b","skill":"q","opened":35,"consumed":50}]}}}"#).unwrap();
        let c:Cast=serde_json::from_str(r#"{"actor":"甲","action":"连携","round":1,"line":2,"track":"a","skill":"q","start":50,"hits":[54,60]}"#).unwrap();
        assert_eq!(r.window(&c).unwrap().opened, 40);
        assert!(c.input.is_none());
    }
}
