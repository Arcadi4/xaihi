use super::super::{Item, library::Member};
use super::{App, Frame, Ink::*, Page, clip, io, rgb, wrap};
use crate::roster::{loadout, tui::library::Team};
use unicode_width::UnicodeWidthStr;

pub(super) fn column(t: f64, end: f64, width: usize) -> usize {
    if end <= 0. {
        return 0;
    }
    ((t / end).clamp(0., 1.) * (width - 1) as f64).round() as usize
}

pub(super) fn glyph(action: &str) -> &'static str {
    match action {
        "普攻" => "●",
        "重击" => "▼",
        "战技" => "◆",
        "连携" => "▲",
        "终结" => "■",
        _ => "?",
    }
}

fn owned(app: &App, m: &Member) -> (String, bool) {
    if !app.roster_error.is_empty() || app.saved.is_none() && app.changes() == 0 {
        return ("未建档".into(), false);
    }
    match app.held.get(&m.name) {
        None => ("未持有".into(), true),
        Some(None) => ("持有·潜未设".into(), false),
        Some(Some(p)) => match m.potential.or(m.simulated_potential) {
            Some(goal) if goal > *p => (format!("P{p} 少{}潜", goal - *p), true),
            Some(goal) if goal < *p => (format!("P{p} 多{}潜", *p - goal), true),
            _ => (format!("P{p}"), false),
        },
    }
}

fn suit(m: &Member) -> Option<(&str, String)> {
    let mut groups = std::collections::BTreeMap::new();
    for (id, name) in m
        .loadout
        .iter()
        .flatten()
        .skip(1)
        .flatten()
        .filter_map(|p| p.suit.as_ref())
    {
        *groups.entry((id, name)).or_insert(0) += 1;
    }
    let best = groups.values().copied().max()?;
    let mut top = groups.iter().filter(|(_, count)| **count == best);
    let ((id, name), _) = top.next()?;
    if best < 2 {
        return None;
    }
    if let Some(((_, second), _)) = top.next() {
        return Some(("", format!("{name} ×2  {second} ×2")));
    }
    Some((id, format!("{name} ×{best}")))
}

impl Frame {
    pub(super) fn plan(&mut self, app: &App, visible: &[usize]) -> io::Result<()> {
        let query = if app.typing {
            format!("/ {}_", app.search)
        } else if app.search.is_empty() {
            "/ 搜索".into()
        } else {
            format!("/ {}", app.search)
        };
        self.put(2, 3, &clip(&query, 18), Muted)?;
        let Some(&id) = visible.get(app.index) else {
            return self.put(
                2,
                6,
                if app.search.is_empty() {
                    "请让 Agent 将方案保存到 .xaihi/exports/"
                } else {
                    "没有匹配结果，Esc 清空搜索"
                },
                Muted,
            );
        };
        let item = &app.files[id];
        self.put(
            22,
            3,
            &format!("{} / {}    {}", app.index + 1, visible.len(), item.label),
            Accent,
        )?;
        if app.page == Page::Axes
            && let Some(scene) = item.scene()
        {
            return self.replay(app, &scene);
        }
        if item.report.is_some() {
            return self.put(
                2,
                6,
                "旧报告缺少逐击回执。请重新运行 xaihi run 并另存 --report。",
                Muted,
            );
        }
        let Some(team) = &item.plan else {
            return self.lines(
                2,
                5,
                self.h - 8,
                app.scroll,
                vec![
                    (Accent, "无法预览，请交给 Agent 检查".into()),
                    (Normal, item.error.clone()),
                    (Muted, item.location.clone()),
                ],
            );
        };
        if app.page == Page::Axes {
            self.instructions(app, team, None)
        } else {
            self.gear(app, item, team)
        }
    }

    fn gear(&mut self, app: &App, item: &Item, team: &Team) -> io::Result<()> {
        let start = 10;
        let stride = (self.w - start) / 4;
        let width = stride - 1;
        let suits = team.members.each_ref().map(suit);
        let green = Lane(rgb(0, 124, 113));
        self.put(2, 5, "队员", Muted)?;
        self.put(2, 6, "方案", Muted)?;
        self.put(2, 7, "我的", Muted)?;
        for (i, m) in team.members.iter().enumerate() {
            let x = start + i * stride;
            let name = clip(
                &format!("{}{}", m.name, if i == 0 { " 主控" } else { "" }),
                width,
            );
            self.put(
                x,
                5,
                &format!("{}{}", name, " ".repeat(width - name.width())),
                if i == app.skill {
                    Selected
                } else {
                    Tile(true, false)
                },
            )?;
            let potential = m
                .potential
                .map(|p| format!("P{p}"))
                .or_else(|| m.simulated_potential.map(|p| format!("模拟 P{p}")))
                .unwrap_or_else(|| "未指定".into());
            self.put(x, 6, &potential, Normal)?;
            let (mine, diff) = owned(app, m);
            self.put(
                x,
                7,
                &clip(&mine, width),
                if diff { Lane(rgb(177, 82, 22)) } else { Muted },
            )?;
        }
        let mut table = Vec::new();
        let mut add = |label: &str, cells: [(String, super::Ink); 4]| {
            let cells = cells.map(|(s, c)| (wrap(&s, width), c));
            let height = cells.iter().map(|(v, _)| v.len()).max().unwrap_or(1).max(1);
            for line in 0..height {
                table.push((
                    if line == 0 {
                        label.to_owned()
                    } else {
                        String::new()
                    },
                    cells
                        .each_ref()
                        .map(|(v, c)| (v.get(line).cloned().unwrap_or_default(), *c)),
                ));
            }
        };
        let gap = || std::array::from_fn(|_| (String::new(), Muted));
        for (slot, label) in loadout::LABELS.iter().enumerate() {
            if slot > 0 && self.h >= 24 {
                add("", gap());
            }
            add(
                label,
                std::array::from_fn(|i| {
                    let m = &team.members[i];
                    let Some(p) = m.loadout.as_ref().and_then(|k| k[slot].as_ref()) else {
                        return ("—".into(), Muted);
                    };
                    let color = if slot == 0 {
                        Accent
                    } else if let Some((id, _)) = &suits[i]
                        && p.suit
                            .as_ref()
                            .is_some_and(|(s, _)| id.is_empty() || s == id)
                    {
                        green
                    } else {
                        Normal
                    };
                    (p.name.clone(), color)
                }),
            );
            if slot == 0 {
                add(
                    "武器潜",
                    team.members.each_ref().map(|m| {
                        let weapon = m.loadout.as_ref().is_some_and(|k| k[0].is_some());
                        (
                            if weapon {
                                m.weapon_potential
                                    .map_or("未指定".into(), |p| format!("P{p}"))
                            } else {
                                "—".into()
                            },
                            Muted,
                        )
                    }),
                );
            }
        }
        if self.h >= 22 {
            add("", gap());
        }
        add(
            "套装",
            suits.map(|s| s.map_or(("—".into(), Muted), |(_, name)| (name, green))),
        );
        let rows = self.h - 11;
        let offset = app.scroll.min(table.len().saturating_sub(rows));
        for (j, (label, cells)) in table.iter().skip(offset).take(rows).enumerate() {
            self.put(2, 9 + j, label, Muted)?;
            for (i, (text, ink)) in cells.iter().enumerate() {
                self.put(start + i * stride, 9 + j, text, *ink)?;
            }
        }
        if let Some(tip) = &team.tip
            && rows > table.len() + 1
        {
            self.put(2, 10 + table.len(), tip, Muted)?;
        }
        let m = &team.members[app.skill];
        let count = m.loadout.iter().flatten().flatten().count();
        let extra = if rows < table.len() {
            format!("行 {}/{}", offset + rows, table.len())
        } else {
            item.location.clone()
        };
        self.put(
            2,
            self.h - 2,
            &format!(
                "{}   已指定 {count}/5   ·   未核对装备库存    {extra}",
                m.name
            ),
            Muted,
        )
    }

    pub(super) fn instructions(
        &mut self,
        app: &App,
        team: &Team,
        selected: Option<usize>,
    ) -> io::Result<()> {
        let Some(t) = &team.timeline else {
            return Ok(());
        };
        let mut lines = vec![];
        if t.casts.iter().all(|c| c.input.is_none()) {
            lines.push((Muted, "按步骤顺序   ·   未指定固定时间".into()));
        }
        let mut focus = 0;
        for (i, c) in t.casts.iter().enumerate() {
            if selected == Some(i) {
                focus = lines.len();
            }
            let s = &team.steps[i];
            let text = format!(
                "{:02}   {} {}   {}   {}",
                i + 1,
                c.actor,
                c.title(),
                team.cue(i, app.frames),
                s.instruction
            );
            let ink = if selected == Some(i) {
                Selected
            } else if c.input.is_none() {
                Accent
            } else {
                Normal
            };
            lines.extend(
                wrap(text.trim_end(), self.w - 4)
                    .into_iter()
                    .map(|v| (ink, v)),
            );
        }
        if let Some(tip) = &team.tip {
            lines.push((Muted, tip.clone()))
        }
        let rows = self.h - 8;
        self.lines(
            2,
            6,
            rows,
            focus.saturating_sub(rows / 2).saturating_add(app.scroll),
            lines,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn gear_counts_by_catalog_id_and_keeps_unknown_potential_separate() {
        let mut m: Member =
            serde_json::from_value(json!({"name":"甲","slot":1,"simulated_potential":3,
            "loadout":[null,{"name":"一"},{"name":"二"},{"name":"三"},{"name":"四"}]}))
            .unwrap();
        for (p, id) in m.loadout.as_mut().unwrap()[1..]
            .iter_mut()
            .zip(["x", "x", "x", "y"])
        {
            p.as_mut().unwrap().suit = Some((id.to_owned(), "同名".into()));
        }
        assert_eq!(suit(&m), Some(("x", "同名 ×3".into())));
        let mut app = App::default();
        app.held.insert("甲".into(), None);
        assert!(!owned(&app, &m).1);
        app.held.insert("甲".into(), Some(0));
        assert_eq!(owned(&app, &m), ("P0 少3潜".into(), true));
    }

    #[test]
    fn pending_actions_stay_between_steps_but_never_gain_receipts() {
        use crossterm::event::KeyCode::*;
        let mut item=Item{plan:Some(serde_json::from_value(json!({
            "schema":"xaihi.team.v1","main_slot":1,"period_frames":360,
            "members":[{"slot":1,"name":"甲"},{"slot":2,"name":"乙"},{"slot":3,"name":"丙"},{"slot":4,"name":"丁"}],
            "steps":[{"slot":1,"action":"战技","at_seconds":0.0},
            {"slot":2,"action":"连携","at_seconds":2.0,"wait":{"event":"ready","delay":30,"maxDelay":30}},
            {"slot":1,"action":"普攻","at_seconds":3.0,"segment":2}]
        })).unwrap()),..Default::default()};
        super::super::super::library::preview(&mut item, None, &[]);
        let scene = item.scene().unwrap();
        let c = scene.casts(1);
        assert_eq!(
            c.iter().map(|c| c.input).collect::<Vec<_>>(),
            [Some(0), None, Some(90)]
        );
        assert!(
            c.iter()
                .all(|c| c.start.is_none() && c.hits.is_empty() && c.end.is_none())
        );
        assert_eq!(c[2].title(), "A2");
        let mut app = App::default();
        for key in [Enter, Up] {
            app.viewport
                .navigate(key, &scene, &mut app.round, &mut app.skill);
        }
        assert_eq!(app.skill, 1);
        app.viewport
            .navigate(Esc, &scene, &mut app.round, &mut app.skill);
        assert_eq!(app.viewport.focus(&c, 0, 180), Some(2));
        for h in 14..=30 {
            let mut f = Frame {
                w: 63,
                h,
                buf: vec![],
            };
            f.replay(&app, &scene).unwrap();
            let output = String::from_utf8(f.buf).unwrap();
            assert!(output.contains("待定 1 步") && !output.contains("命中"));
        }
    }
}
