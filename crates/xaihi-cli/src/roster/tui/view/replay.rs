use super::super::replay::{Cast, Scene};
use super::plans::{column, glyph};
use super::{App, Frame, Ink::*, clip, io, rgb};
use unicode_width::UnicodeWidthStr;

fn at(frame: u32, base: u32, frames: bool) -> String {
    let local = i64::from(frame) - i64::from(base);
    if frames {
        format!("{local}f")
    } else {
        format!("{:.2}s", local as f64 / 30.)
    }
}

// One instruction per press, with adjacent stages of the same chain folded.
fn order(casts: &[&Cast]) -> String {
    let mut steps = Vec::new();
    let mut i = 0;
    while i < casts.len() {
        let c = casts[i];
        let mut text = if i > 0 && casts[i - 1].actor == c.actor {
            c.title()
        } else {
            format!("{}{}", c.actor, c.title())
        };
        if c.label() == "普攻"
            && let Some(first) = c.stage
        {
            let mut last = first;
            while let Some(next) = casts.get(i + 1)
                && next.actor == c.actor
                && next.label() == "普攻"
                && let Some(n) = next.stage
                && n.checked_sub(1) == Some(last)
            {
                last += 1;
                i += 1;
            }
            if first != last {
                text.push_str(&format!("–A{last}"));
            }
        }
        steps.push(text);
        i += 1;
    }
    steps.join(" → ")
}

fn hit_times(hits: &[u32], fmt: impl Fn(u32) -> String) -> String {
    hits.chunk_by(|a, b| a == b)
        .map(|same| {
            let mut text = fmt(same[0]);
            if same.len() > 1 {
                text.push_str(&format!(" ×{}", same.len()));
            }
            text
        })
        .collect::<Vec<_>>()
        .join("   ")
}

// A player input wins a crowded column, even on the whole-round view.
fn priority(symbol: &str) -> u8 {
    match symbol {
        "•" => 1,
        "○" | "◎" | "↻" => 2,
        _ => 3,
    }
}

fn merge(
    cell: &mut (&'static str, super::Ink, u32),
    symbol: &'static str,
    color: super::Ink,
    frame: u32,
) {
    let (old, _, time) = *cell;
    if time == frame && matches!((old, symbol), ("○", "•") | ("•", "○")) {
        if symbol == "○" {
            cell.1 = color;
        }
        cell.0 = "◎";
    } else if priority(symbol) > priority(old) {
        *cell = (symbol, color, frame);
    } else if priority(symbol) == priority(old)
        && priority(old) >= 2
        && (time != frame || old != symbol)
    {
        *cell = ("×", Muted, frame);
    }
}

impl Frame {
    pub(super) fn replay(&mut self, app: &App, r: &Scene<'_>) -> io::Result<()> {
        let t = r.timeline;
        let round = app.round % r.cycles + 1;
        let base = (round - 1) * r.period;
        let end = base + r.period;
        let fmt = |v| at(v, base, app.frames);
        let view = &app.viewport;
        let span = view.width(r);
        let left = base + view.left;
        let right = left + span;
        let casts = r.casts(round);
        let status = if r.report.is_some_and(|v| !v.ok) {
            "  执行有异常"
        } else {
            ""
        };
        let width = self.w - 18;
        let focus = view.focus(&casts, base, span).map(|i| casts[i]);
        let heading = if r.plan.is_some() && self.w < 86 {
            format!("计划输入  {}–{}", fmt(left), fmt(right))
        } else if r.plan.is_some() {
            format!("计划输入   {} – {}  /  {}", fmt(left), fmt(right), fmt(end))
        } else if self.w < 86 {
            format!(
                "模拟 {round}/{}  {}–{}{status}",
                r.cycles,
                fmt(left),
                fmt(right)
            )
        } else {
            format!(
                "Endaxis 模拟   第 {round}/{} 轮   {} – {}  /  {}{status}",
                r.cycles,
                fmt(left),
                fmt(right),
                fmt(end)
            )
        };
        self.put(2, 4, &heading, Muted)?;
        if !view.inspect {
            let target = match focus {
                Some(c) => format!(
                    "Enter  {} {}  {}",
                    c.actor,
                    c.title(),
                    c.time().map(fmt).unwrap_or_default()
                ),
                None => "本屏无输入".into(),
            };
            let target = clip(&target, self.w.saturating_sub(heading.width() + 6));
            self.put(self.w - 2 - target.width(), 4, &target, Accent)?;
            let x = 14;
            let (stride, row) = match self.h {
                14..=16 => (1, 6),
                17..=21 => (2, 7),
                22..=25 => (3, 7),
                26..=27 => (4, 7),
                28..=29 => (4, 8),
                _ => (5, 8),
            };
            let pos =
                |f: u32| x + column(f64::from(f.saturating_sub(left)), f64::from(span), width);
            let inside = |f: u32| (left..right).contains(&f);
            let ruler = row - 1 - usize::from(stride >= 2);
            let mut ticks = vec![];
            let slots = (width / 12).max(2);
            let interval = [
                1, 2, 3, 5, 10, 15, 30, 60, 90, 150, 300, 600, 900, 1500, 3000, 6000, 9000,
            ]
            .into_iter()
            .find(|&step| span.div_ceil(step) <= slots as u32)
            .unwrap_or(span);
            let first = view.left.div_ceil(interval) * interval;
            for local in (first..=view.left + span).step_by(interval as usize) {
                let f = base + local;
                let label = fmt(f);
                self.put(
                    (pos(f) - label.len() / 2).min(self.w - label.len()),
                    ruler,
                    &label,
                    Muted,
                )?;
                ticks.push(pos(f));
            }
            let open = Lane(rgb(145, 76, 169));
            let heavy = Lane(rgb(177, 82, 22));
            let hit = Lane(rgb(0, 124, 113));
            let running = Running(rgb(109, 147, 203));
            let openings = r
                .report
                .map(|v| v.openings(left, right))
                .unwrap_or_default();
            let lit: std::collections::BTreeSet<_> = openings.iter().map(|g| g.frame).collect();
            let mut visible = std::collections::BTreeSet::new();
            // Join lanes at an exact receipt frame, before writing any labels.
            for group in &openings {
                let Some(c) = group.source else { continue };
                if stride < 3 || !c.hits.contains(&group.frame) {
                    continue;
                }
                let lanes = t.actors.iter().enumerate().filter_map(|(i, a)| {
                    (a.name == c.actor || group.targets.contains(&a.name.as_str())).then_some(i)
                });
                if let (Some(a), Some(b)) = (lanes.clone().min(), lanes.max()) {
                    for line in row + a * stride + 1..row + b * stride {
                        self.put(pos(group.frame), line, "┊", Lane(rgb(183, 144, 198)))?;
                    }
                }
            }
            for (i, actor) in t.actors.iter().enumerate() {
                let y = row + i * stride;
                self.put(2, y, &clip(&actor.name, x - 3), Normal)?;
                self.put(x, y, &"─".repeat(width), Rule)?;
                for tick in &ticks {
                    self.put(*tick, y, "┼", Rule)?;
                }
                let mut marks = std::collections::BTreeMap::new();
                let mut mark = |f: u32, symbol: &'static str, color| {
                    if !inside(f) {
                        return;
                    }
                    let cell = marks.entry(pos(f)).or_insert((symbol, color, f));
                    merge(cell, symbol, color, f);
                };
                let casts = t.casts.iter().filter(|c| c.actor == actor.name);
                let mut active = vec![false; self.w];
                for c in casts.clone() {
                    if let (Some(start), Some(stop)) = (c.start, c.end)
                        && start < right
                        && stop > left
                        && stop > start
                    {
                        let a = pos(start.max(left));
                        let b = pos(stop.min(right));
                        if b > a {
                            active[a..b].fill(true);
                            self.put(a, y, &"━".repeat(b - a), running)?;
                            visible.insert("━");
                        }
                    }
                }
                for w in r
                    .report
                    .into_iter()
                    .flat_map(|r| &r.axis.observations.windows)
                    .filter(|w| w.track == actor.track)
                {
                    let stop = w.consumed.or(w.cleared).or(w.expired);
                    if let Some(stop) = stop
                        && stop > left
                        && w.opened < right
                    {
                        let a = pos(w.opened.max(left));
                        let b = pos(stop.min(right));
                        if b > a {
                            let mut start = a;
                            for part in active[a..b].chunk_by(|a, b| a == b) {
                                self.put(
                                    start,
                                    y,
                                    &"━".repeat(part.len()),
                                    if part[0] {
                                        Running(rgb(145, 76, 169))
                                    } else {
                                        open
                                    },
                                )?;
                                start += part.len();
                            }
                        }
                    }
                    mark(w.opened, if w.repeated { "↻" } else { "○" }, open);
                }
                let mut titles = std::collections::BTreeMap::new();
                for c in casts {
                    if let Some(&first) = c.key_hits().first() {
                        mark(first, "•", hit);
                    }
                    for &f in &c.hits {
                        if lit.contains(&f) {
                            mark(f, "•", hit);
                        }
                    }
                    if let Some(f) = c.input.filter(|&f| inside(f)) {
                        let rejected = c.accepted == Some(false);
                        let ink = if c.label() == "重击" { heavy } else { Accent };
                        mark(f, if rejected { "!" } else { glyph(c.label()) }, ink);
                        titles.insert(
                            f,
                            if rejected {
                                "拒绝".into()
                            } else {
                                clip(&c.title(), 8)
                            },
                        );
                    }
                }
                let focused = focus
                    .filter(|c| c.actor == actor.name)
                    .and_then(|c| c.input);
                // For close pairs, align the earlier time to the left and the
                // later one to the right so both still touch their markers.
                let columns = marks.keys().copied().collect::<Vec<_>>();
                let mut marks = marks.into_iter().collect::<Vec<_>>();
                marks.sort_by_key(|(col, (symbol, _, _))| {
                    (
                        focused.is_none_or(|f| pos(f) != *col),
                        std::cmp::Reverse(priority(symbol)),
                    )
                });
                let mut labels = [vec![false; self.w], vec![false; self.w]];
                for (col, (symbol, color, frame)) in marks {
                    let selected = focused.is_some_and(|f| pos(f) == col);
                    let ink = match color {
                        _ if selected => Selected,
                        Lane(c) if active[col] => Running(c),
                        Accent if active[col] => Running(super::BLUE),
                        _ => color,
                    };
                    self.put(col, y, symbol, ink)?;
                    visible.insert(symbol);
                    if symbol == "×" {
                        continue;
                    }
                    let time = fmt(frame);
                    for (i, text) in [titles.get(&frame), Some(&time)].into_iter().enumerate() {
                        let Some(text) = text else { continue };
                        if stride < i + 2 {
                            continue;
                        }
                        let len = text.width();
                        let center = (col - len / 2).min(self.w - len);
                        let index = columns.partition_point(|&x| x < col);
                        let anchor = if i == 1 && index > 0 && col - columns[index - 1] <= len {
                            col.min(self.w - len)
                        } else {
                            center
                        };
                        for start in [anchor, center, center - 1, center + 1, col + 1 - len, col] {
                            let end = start + len;
                            if end > self.w
                                || labels[i][start - 1..(end + 1).min(self.w)].contains(&true)
                            {
                                continue;
                            }
                            self.put(
                                start,
                                y - 1 + i * 2,
                                text,
                                if selected && i == 0 { Selected } else { color },
                            )?;
                            labels[i][start..end].fill(true);
                            break;
                        }
                    }
                }
            }
            let y = self.h - 3;
            if row + 3 * stride + usize::from(stride >= 3) < y - 1 {
                let inputs: Vec<_> = casts
                    .iter()
                    .copied()
                    .filter(|c| c.input.is_some_and(inside) && c.accepted != Some(false))
                    .collect();
                if !inputs.is_empty() {
                    let steps = order(&inputs);
                    self.put(
                        2,
                        y - 1,
                        if r.plan.is_some() {
                            "定时输入"
                        } else {
                            "按键顺序"
                        },
                        Muted,
                    )?;
                    if steps.width() <= self.w - x {
                        self.put(x, y - 1, &steps, Normal)?;
                    } else {
                        self.put(
                            x,
                            y - 1,
                            &format!("本屏 {} 次输入，按 + 放大查看", inputs.len()),
                            Muted,
                        )?;
                    }
                }
            }
            let mut col = 2;
            for (symbol, title, ink) in [
                ("●", "普攻", Accent),
                ("▼", "重击", heavy),
                ("◆", "战技", Accent),
                ("▲", "连携", Accent),
                ("■", "终结", Accent),
                ("━", "动作", running),
                ("○", "亮起", open),
                ("↻", "再亮", open),
                ("•", "命中", hit),
                ("◎", "命中并亮起", open),
                ("!", "拒绝", Accent),
                ("×", "重叠", Muted),
            ] {
                if visible.contains(symbol) {
                    let title = if self.w < 74 && symbol == "◎" {
                        "命中亮起"
                    } else {
                        title
                    };
                    self.put(col, y, symbol, ink)?;
                    self.put(col + 2, y, title, Muted)?;
                    col += title.width()
                        + if self.w < 74 {
                            2
                        } else if self.w < 96 {
                            3
                        } else {
                            5
                        };
                }
            }
            if let Some(team) = r.plan {
                let pending = t
                    .casts
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.input.is_none())
                    .map(|(i, c)| {
                        format!(
                            "{} {}{} · {}",
                            i + 1,
                            c.actor,
                            c.title(),
                            team.cue(i, app.frames)
                        )
                    })
                    .collect::<Vec<_>>();
                if !pending.is_empty() {
                    self.put(2, y + 1, &format!("待定 {} 步", pending.len()), Accent)?;
                    let room = self.w - x - 13;
                    let mut summary = String::new();
                    for (i, text) in pending.iter().enumerate() {
                        if summary.width() + text.width() + 4 > room {
                            if i == 0 {
                                summary = format!("{}…", clip(text, room - 1));
                            } else {
                                summary.push_str("  …");
                            }
                            break;
                        }
                        if i > 0 {
                            summary.push_str("    ");
                        }
                        summary.push_str(text);
                    }
                    self.put(x, y + 1, &summary, Normal)?;
                    return self.put(self.w - 12, y + 1, "Enter 全部", Muted);
                }
            }
            let a = x + column(f64::from(view.left), f64::from(r.period), width);
            let b = x + column(f64::from(view.left + span), f64::from(r.period), width);
            self.put(
                2,
                y + 1,
                if r.plan.is_some() {
                    "计划位置"
                } else {
                    "本轮位置"
                },
                Muted,
            )?;
            self.put(x, y + 1, &"─".repeat(width), Rule)?;
            self.put(a, y + 1, &"━".repeat(b - a + 1), Accent)?;
            return Ok(());
        }
        let selected = casts.get(app.skill);
        if let Some(plan) = r.plan {
            return self.instructions(app, plan, selected.map(|c| c.line as usize - 1));
        }
        let Some(r) = r.report else { return Ok(()) };
        let mut rows = vec![];
        if selected.is_none() {
            rows.push((Accent, "此段没有输入，↑↓ 浏览本轮动作".into()));
        }
        if let Some(c) = selected {
            let pot = t
                .actors
                .iter()
                .find(|a| a.name == c.actor)
                .and_then(|a| a.potential)
                .map_or(String::new(), |v| format!(" P{v}"));
            let window = r.window(c);
            let lights: Vec<_> = window
                .into_iter()
                .flat_map(|w| w.earlier.iter().copied().chain([w.opened]))
                .collect();
            let open = lights.first().copied();
            let points = [open, c.input, c.start]
                .into_iter()
                .flatten()
                .chain(c.hits.iter().copied())
                .collect::<Vec<_>>();
            let lo = points.iter().copied().min().unwrap_or(base);
            let hi = points.iter().copied().max().unwrap_or(lo);
            let pos = |v: u32| column(f64::from(v - lo), f64::from(hi - lo), width - 4);
            rows.push((
                Accent,
                format!(
                    "{}{pot}  {}   ·   轴第 {} 行   ·   动作 {}/{}",
                    c.actor,
                    c.title(),
                    c.line,
                    app.skill + 1,
                    casts.len()
                ),
            ));
            rows.push((Muted, " ".into()));
            for (label, values) in [
                ("亮起", lights.as_slice()),
                (
                    if c.accepted == Some(false) {
                        "拒绝"
                    } else {
                        "输入"
                    },
                    c.input.as_slice(),
                ),
                ("起手", c.start.as_slice()),
                ("命中", c.hits.as_slice()),
            ] {
                if (label == "亮起" && open.is_none() && c.action != "连携")
                    || (label == "起手" && c.start == c.input)
                    || (label == "命中" && c.hits.is_empty())
                {
                    continue;
                }
                let mut track = vec!['┄'; width - 4];
                for &v in values {
                    track[pos(v)] = match label {
                        "命中" => '•',
                        "输入" => glyph(c.label()).chars().next().unwrap_or('?'),
                        "亮起" => '○',
                        _ => '●',
                    };
                }
                let first = values.first().map_or("—".into(), |&v| fmt(v));
                rows.push((
                    match label {
                        _ if values.is_empty() => Muted,
                        "亮起" => Lane(rgb(145, 76, 169)),
                        "输入" => Accent,
                        "命中" => Muted,
                        _ => Normal,
                    },
                    format!(
                        "{label}   {first:>8}   {}",
                        track.iter().collect::<String>()
                    ),
                ));
            }
            rows.push((Muted, " ".into()));
            if lights.len() > 1 {
                rows.push((
                    Lane(rgb(145, 76, 169)),
                    format!(
                        "{} 首次亮起   {} 再次亮起   仅用一次连携",
                        fmt(lights[0]),
                        hit_times(&lights[1..], fmt)
                    ),
                ));
            }
            for group in r.openings(base, end) {
                if group.source.is_some_and(|s| std::ptr::eq(s, *c))
                    || (group.confirmed
                        && lights.contains(&group.frame)
                        && group.targets.contains(&c.actor.as_str()))
                {
                    rows.push((
                        Lane(rgb(145, 76, 169)),
                        format!("{}   {}", fmt(group.frame), group.text()),
                    ));
                }
            }
            if let (Some(a), Some(b)) = (open, c.input)
                && b >= a
            {
                rows.push((Normal, format!("亮起后 {} 按下", at(b, a, app.frames))));
            }
            if let (Some(start), Some(&first)) = (c.start, c.hits.first())
                && first >= start
            {
                rows.push((
                    Normal,
                    format!(
                        "起手后 {} 首次命中   ·   共 {} 次命中",
                        at(first, start, app.frames),
                        c.hits.len()
                    ),
                ));
            }
            if let (Some(start), Some(stop)) = (c.start, c.end)
                && stop >= start
            {
                rows.push((
                    Normal,
                    format!(
                        "{} {}   ·   动作持续 {}",
                        fmt(stop),
                        if c.interrupted {
                            "被打断"
                        } else {
                            "自然结束"
                        },
                        at(stop, start, app.frames)
                    ),
                ));
            }
            if c.hits.len() > 1 {
                rows.push((Muted, format!("逐击   {}", hit_times(&c.hits, fmt))));
            }
            if !c.followups.is_empty() || c.next_input().is_some() {
                rows.push((Muted, " ".into()));
            }
            for w in &c.followups {
                rows.push((
                    Lane(rgb(0, 124, 113)),
                    format!(
                        "{} – {}   可接{}",
                        fmt(w.first),
                        fmt(w.last),
                        w.actions.join("、")
                    ),
                ));
            }
            if let Some(f) = c.next_input()
                && !c.followups.iter().any(|w| w.first == f)
            {
                rows.push((Normal, format!("{}   可操作边界后的首帧", fmt(f))));
            }
            if !c.followups.is_empty() {
                rows.push((Muted, "能否施放还取决于资源、冷却和目标。".into()));
            }
        }
        if !r.axis.skipped_lines.is_empty() {
            let skipped = r
                .axis
                .skipped_lines
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join("、");
            rows.push((Muted, format!("未参与回放   轴第 {skipped} 行")));
        }
        self.lines(2, 6, self.h - 8, app.scroll, rows)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::replay::Report;
    use super::*;
    use serde_json::json;

    #[test]
    fn one_press_marks_repeated_openings_separately() {
        let data = json!({
            "schema":"xaihi.endaxis.loop.v1","backend":"endaxis","fps":30,"period":180,"cycles":1,"ok":true,
            "axis":{
              "observations":{"windows":[
                {"sourceId":"a","skill":"q","id":1,"opened":12,"cleared":70,"clearedBy":3},
                {"sourceId":"a","skill":"q","id":2,"opened":30,"cleared":70,"clearedBy":3},
                {"sourceId":"a","skill":"q","id":3,"opened":41,"consumed":70},
                {"sourceId":"a","skill":"q","id":4,"opened":90,"expired":130}]},
              "timeline":{"actors":[{"track":"a","name":"甲"},{"track":"b","name":"乙"},
                      {"track":"c","name":"丙"},{"track":"d","name":"丁"}],
                "casts":[{"actor":"甲","track":"a","skill":"q","action":"连携","round":1,"line":2,
                           "input":70,"start":70,"hits":[80,80,85]}]}
            }
        });
        let r = Report::read(&data.to_string()).unwrap();
        assert_eq!(
            r.axis
                .observations
                .windows
                .iter()
                .map(|w| w.repeated)
                .collect::<Vec<_>>(),
            [false, true, true, false]
        );
        assert_eq!(r.openings(0, 180).len(), 4);
        assert_eq!(
            r.window(r.scene().unwrap().casts(1)[0]).unwrap().earlier,
            [12, 30]
        );
        let mut app = App {
            frames: true,
            ..App::default()
        };
        let mut overview = Frame {
            buf: vec![],
            w: 99,
            h: 26,
        };
        overview.replay(&app, &r.scene().unwrap()).unwrap();
        let main = String::from_utf8(overview.buf).unwrap();
        assert!(
            main.contains("再亮") && main.contains("↻") && main.contains("Enter  甲 连携  70f")
        );
        app.viewport.inspect = true;
        let mut f = Frame {
            buf: vec![],
            w: 99,
            h: 26,
        };
        f.replay(&app, &r.scene().unwrap()).unwrap();
        let detail = String::from_utf8(f.buf).unwrap();
        assert!(detail.contains("12f 首次亮起") && detail.contains("41f 再次亮起"));
        assert!(detail.contains("80f ×2   85f") && !detail.contains("90f"));
    }

    #[test]
    fn summary_folds_only_consecutive_stages_and_keeps_the_heavy_input() {
        let casts: Vec<Cast> = [1, 2, 3, 4, 5]
            .into_iter()
            .map(|n| {
                serde_json::from_value(json!({
                    "actor":"甲","action":"普攻","round":1,"line":2,"input":n*10,
                    "basicStage":n,"hits":[n*10+5],"heavyHits":if n==5 {vec![55]} else {vec![]}
                }))
                .unwrap()
            })
            .collect();
        assert_eq!(order(&casts.iter().collect::<Vec<_>>()), "甲A1–A4 → 重击");
        assert_eq!(
            order(&[&casts[0], &casts[2], &casts[4]]),
            "甲A1 → A3 → 重击"
        );
    }

    #[test]
    fn overview_shows_inputs_and_keeps_trigger_evidence_in_details() {
        let window = json!({"sourceId":"b","skill":"q","opened":32,"sequence":7,"consumed":45});
        let mut data = json!({
            "schema":"xaihi.endaxis.loop.v1","backend":"endaxis","fps":30,"period":180,"cycles":1,"ok":true,
            "axis":{
              "observations":{"windows":[window,{"sourceId":"d","skill":"r","opened":60}],
                  "consumedBuffs":[{"frame":60,"castId":"s"}]},
              "timeline":{"actors":[{"track":"a","name":"甲"},{"track":"b","name":"乙"},
                      {"track":"c","name":"丙"},{"track":"d","name":"丁"}],
                "casts":[{"id":"h","actor":"甲","action":"普攻","round":1,"line":1,"input":17,
                     "hits":[28,32],"heavyHits":[32],"followups":[{"first":40,"last":55,"actions":["战技"]}]},
                    {"id":"s","actor":"丙","action":"战技","round":1,"line":2,"input":58,"hits":[80]}]},
              "trace":{"receiptsMatched":true,"id":"h","combos":[{"passed":true,"window":window}]}
            }
        });
        let r = Report::read(&data.to_string()).unwrap();
        let mut app = App {
            frames: true,
            ..App::default()
        };
        let render = |app: &App, w, h| {
            let mut frame = Frame { buf: vec![], w, h };
            frame.replay(app, &r.scene().unwrap()).unwrap();
            String::from_utf8(frame.buf).unwrap()
        };
        let main = render(&app, 99, 26);
        assert!(main.contains("▼") && main.contains("甲重击 → 丙战技"));
        assert!(!main.contains("状态") && !main.contains("同帧") && !main.contains("28f"));
        assert!(!main.contains("可接") && !main.contains("可衔接") && !main.contains("╞"));
        for h in 14..=32 {
            assert!(render(&app, 63, h).contains("▼"));
        }
        app.viewport.inspect = true;
        let detail = render(&app, 99, 26);
        assert!(detail.contains("40f – 55f   可接战技"));
        assert!(detail.contains("甲重击命中   →   触发乙连携"));
        assert!(detail.contains("28f   32f"));
        assert_eq!(r.scene().unwrap().casts(1)[0].label_at(28), "普攻");
        data["axis"]["trace"]["combos"][0]["window"]["sequence"] = json!(8);
        data["axis"]["timeline"]["casts"][0]
            .as_object_mut()
            .unwrap()
            .remove("heavyHits");
        let old = Report::read(&data.to_string()).unwrap();
        assert!(
            old.openings(0, 40)[0]
                .text()
                .contains("甲普攻命中   ·   同帧乙连携亮起")
        );
        data["axis"]["timeline"]["casts"][1]["hits"] = json!([32]);
        let ambiguous = Report::read(&data.to_string()).unwrap();
        assert_eq!(ambiguous.openings(0, 40)[0].text(), "乙连携亮起");
    }
    #[test]
    fn low_priority_hits_never_hide_inputs_or_openings() {
        let mut mark = ("•", Muted, 12);
        merge(&mut mark, "○", Accent, 12);
        assert_eq!(mark.0, "◎");
        merge(&mut mark, "▲", Accent, 13);
        merge(&mut mark, "•", Muted, 14);
        assert_eq!((mark.0, mark.2), ("▲", 13));
        merge(&mut mark, "◆", Accent, 14);
        assert_eq!(mark.0, "×");
    }
}
