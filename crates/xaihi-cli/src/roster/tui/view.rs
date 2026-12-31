mod plans;
mod replay;
mod timing;
use super::{App, Page};
use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Color, Print, ResetColor, SetBackgroundColor, Stylize},
    terminal::{Clear, ClearType},
};
use std::io::{self, Write};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

// The grid and the navigation keys must always use the same stride.
pub(super) fn columns(w: usize) -> usize {
    ((w.saturating_sub(3)) / 20).clamp(2, 6)
}

fn ownership(app: &App, name: &str) -> String {
    match app.held.get(name) {
        Some(Some(p)) => format!("{p} 潜"),
        Some(None) => "潜能未设".into(),
        None => String::new(),
    }
}
const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb { r, g, b }
}
const PAPER: Color = rgb(250, 251, 252);
const BLUE: Color = rgb(41, 87, 191);
const TEXT: Color = rgb(39, 51, 65);
const SOFT: Color = rgb(90, 103, 119);

// Batch the frame into one write. NO_COLOR still has explicit text markers.
struct Frame {
    buf: Vec<u8>,
    w: usize,
    h: usize,
}
#[derive(Clone, Copy)]
enum Ink {
    Normal,
    Muted,
    Accent,
    Selected,
    Tile(bool, bool),
    Rule,
    Lane(Color),
    Running(Color),
}
use Ink::*;
impl Frame {
    fn put(&mut self, x: usize, y: usize, s: &str, style: Ink) -> io::Result<()> {
        if x >= self.w || y >= self.h {
            return Ok(());
        }
        let label = clip(s, self.w - x).stylize();
        let text = match style {
            Running(color) => label.with(color).on(rgb(225, 235, 250)).bold(),
            Lane(color) => label.with(color).on(PAPER).bold(),
            Normal => label.with(TEXT).on(PAPER),
            Muted => label.with(SOFT).on(PAPER),
            Accent => label.with(BLUE).on(PAPER).bold(),
            Selected => label.white().on(BLUE).bold(),
            Rule => label.with(rgb(199, 205, 212)).on(PAPER),
            Tile(held, meta) => label
                .with(if meta || !held { SOFT } else { TEXT })
                .on(if held {
                    rgb(231, 235, 241)
                } else {
                    rgb(239, 241, 243)
                }),
        };
        queue!(self.buf, MoveTo(x as u16, y as u16), Print(text))
    }

    fn header(&mut self, page: Page, app: &App) -> io::Result<()> {
        self.put(2, 1, "xaihi", Normal)?;
        for (i, (tab, name)) in [
            (Page::Roster, "1 干员"),
            (Page::Teams, "2 配队"),
            (Page::Axes, "3 排轴"),
        ]
        .iter()
        .enumerate()
        {
            self.put(
                11 + i * 10,
                1,
                name,
                if page == *tab { Accent } else { Muted },
            )?;
        }
        let count = if app.changes() > 0 {
            format!("待保存 {}", app.changes())
        } else {
            format!("持有 {} / {}", app.held.len(), app.cards.len())
        };
        self.put(
            self.w - 16,
            1,
            &count,
            if app.changes() > 0 { Accent } else { Muted },
        )
    }

    fn grid(&mut self, app: &App, visible: &[usize]) -> io::Result<()> {
        self.put(2, 4, "我的干员", Normal)?;
        let all = app.cards.len();
        let held = app.held.len();
        for (i, label) in [
            format!("全部 {all}"),
            format!("持有 {held}"),
            format!("未持有 {}", all.saturating_sub(held)),
        ]
        .iter()
        .enumerate()
        {
            self.put(
                14 + i * 11,
                4,
                label,
                if i == app.filter { Accent } else { Muted },
            )?;
        }
        let search = if app.typing {
            format!("/ {}_", app.search)
        } else if app.search.is_empty() {
            "/ 搜索".into()
        } else {
            format!("/ {}", app.search)
        };
        self.put(
            (self.w - 18).max(46),
            4,
            &search,
            if app.typing { Accent } else { Muted },
        )?;
        let cols = columns(self.w);
        let stride = (self.w - 3) / cols;
        let width = stride - 2;
        let rows = (self.h - 10) / 3;
        let start = (app.index / cols).saturating_sub(rows - 1) * cols;
        for (i, &id) in visible.iter().enumerate().skip(start).take(cols * rows) {
            let item = &app.cards[id];
            let held = app.held.contains_key(&item.label);
            let mark = match app.held.get(&item.label) {
                Some(Some(p)) => format!("P{p}"),
                Some(None) => "✓ ".into(),
                None => "· ".into(),
            };
            let focus = i == app.index;
            let x = 2 + i % cols * stride;
            let y = 6 + (i - start) / cols * 3;
            let name = clip(&item.label, width - 5);
            let pad = width - 5 - name.width();
            let label = format!(
                "{} {name}{}{mark} ",
                if focus { "›" } else { " " },
                " ".repeat(pad)
            );
            let meta = clip(&item.source, width - 2);
            let desc = format!("  {meta}{}", " ".repeat(width - 2 - meta.width()));
            self.put(
                x,
                y,
                &label,
                if focus { Selected } else { Tile(held, false) },
            )?;
            self.put(
                x,
                y + 1,
                &desc,
                if focus { Selected } else { Tile(held, true) },
            )?;
        }
        self.put(2, self.h - 5, &"─".repeat(self.w - 5), Rule)?;
        if let Some(&id) = visible.get(app.index) {
            let item = &app.cards[id];
            self.put(
                2,
                self.h - 4,
                &format!(
                    "{}    {}   {}",
                    item.label,
                    item.source,
                    ownership(app, &item.label)
                ),
                Accent,
            )?;
            {
                self.put(
                    self.w - 30,
                    self.h - 4,
                    if app.held.contains_key(&item.label) {
                        "空格 取消持有  Enter 动作帧"
                    } else {
                        "空格 设为持有  Enter 动作帧"
                    },
                    Muted,
                )?;
            }
        } else {
            self.put(2, 6, "没有匹配的干员，Esc 清空搜索，Tab 切换范围", Muted)?;
        }
        Ok(())
    }

    fn timing(&mut self, app: &App, visible: &[usize]) -> io::Result<()> {
        let x = (self.w / 3).min(26);
        let rows = self.h - 8;
        let query = if app.typing {
            format!("/ {}_", app.search)
        } else if app.search.is_empty() {
            "/ 搜索".into()
        } else {
            format!("/ {}", app.search)
        };
        self.put(2, 3, &clip(&query, x - 4), Muted)?;
        let start = app
            .index
            .saturating_sub(rows / 2)
            .min(visible.len().saturating_sub(rows));
        for (i, &id) in visible.iter().enumerate().skip(start).take(rows) {
            let item = &app.items()[id];
            let name = clip(&item.label, x - 9);
            let mark = match app.held.get(&item.label) {
                Some(Some(p)) => format!(" P{p}"),
                Some(None) => " ✓".into(),
                None => String::new(),
            };
            let focus = i == app.index;
            self.put(
                2,
                5 + i - start,
                &format!("{} {name}{mark} ", if focus { "›" } else { " " }),
                if focus { Selected } else { Normal },
            )?;
        }
        let Some(&id) = visible.get(app.index) else {
            return self.put(2, 5, "没有匹配的干员，Esc 清空搜索，Tab 切换范围", Muted);
        };
        let item = &app.cards[id];
        self.put(
            x,
            3,
            &format!(
                "{}   {}   ·   {}",
                item.label,
                item.source,
                ownership(app, &item.label)
            ),
            Accent,
        )?;
        let mut sections = vec![];
        let tabs = item
            .details
            .iter()
            .enumerate()
            .map(|(i, skill)| {
                let label = skill.title.split_whitespace().next().unwrap_or("");
                if i == app.skill {
                    format!("[{label}]")
                } else {
                    label.into()
                }
            })
            .collect::<Vec<_>>()
            .join("   ");
        sections.push((Normal, tabs));
        if let Some(skill) = item.details.get(app.skill) {
            sections.extend(timing::chart(skill, self.w - x - 2));
        }
        self.lines(x, 5, rows, app.scroll, sections)
    }

    fn lines(
        &mut self,
        x: usize,
        y: usize,
        rows: usize,
        scroll: usize,
        sections: Vec<(Ink, String)>,
    ) -> io::Result<()> {
        let mut lines = vec![];
        for (color, text) in sections {
            lines.extend(wrap(&text, self.w - x - 2).into_iter().map(|l| (l, color)));
        }
        let offset = scroll.min(lines.len().saturating_sub(rows));
        for (i, (line, color)) in lines.iter().skip(offset).take(rows).enumerate() {
            self.put(x, y + i, line, *color)?;
        }
        if lines.len() > rows {
            self.put(
                self.w - 15,
                self.h - 2,
                &format!("{} / {}", offset + rows, lines.len()),
                Muted,
            )?;
        }
        Ok(())
    }

    fn browser(&mut self, app: &App, visible: &[usize]) -> io::Result<()> {
        match app.page {
            Page::Roster if app.detail => self.timing(app, visible)?,
            Page::Roster => self.grid(app, visible)?,
            _ => self.plan(app, visible)?,
        }
        let hint = if app.quitting {
            "名单有修改，再按 q 放弃，其他键返回"
        } else if app.typing {
            "输入关键词   Enter 确认   Esc 清空"
        } else {
            match app.page {
                Page::Roster if app.detail => {
                    "←→ 切换技能   PgUp/Dn 滚动   p 潜能   s 保存   Esc 返回"
                }
                Page::Roster => {
                    if !app.roster_error.is_empty() {
                        self.put(2, self.h - 3, &app.roster_error, Accent)?;
                    }
                    "方向键 移动   Tab 筛选   / 搜索   p 潜能   s 保存   q 退出"
                }
                Page::Teams => "↑↓ 配队   ←→ 队员   PgUp/Dn 滚动   / 搜索   q 退出",
                Page::Axes
                    if visible.get(app.index).is_some_and(|&i| {
                        app.files[i].plan.is_some() && app.files[i].scene().is_some()
                    }) =>
                {
                    if app.viewport.inspect {
                        "↑↓ 选步骤   PgUp/Dn 滚动   Esc 收起   Tab 秒/帧   e 导出"
                    } else if self.w < 90 {
                        "←→ 平移  , . 选动作  Enter 步骤  +/- 缩放  ↑↓ 选轴  e 导出"
                    } else {
                        "←→ 平移  , . 选动作  Enter 步骤  +/- 缩放  0 全轴  ↑↓ 选轴  Tab 单位  e 导出"
                    }
                }
                Page::Axes
                    if visible
                        .get(app.index)
                        .is_some_and(|&i| app.files[i].report.is_some()) =>
                {
                    if app.viewport.inspect {
                        "↑↓ 动作   PgUp/Dn 滚动   +/- 缩放   Esc 收起   e 导出 Endaxis"
                    } else if self.w < 90 {
                        "←→ 平移  , . 选动作  Enter 详情  +/- 缩放  ↑↓ 选轴  e 导出"
                    } else {
                        "←→ 平移  , . 选动作  Enter 详情  +/- 缩放  0 全轮  ↑↓ 选轴  [ ] 换轮  Tab 单位  e 导出"
                    }
                }
                Page::Axes => "↑↓ 选轴   Tab 秒/帧   PgUp/Dn 明细   / 搜索   e 导出 Endaxis",
            }
        };
        self.put(
            2,
            self.h - 1,
            hint,
            if app.quitting { Accent } else { Muted },
        )
    }
}
pub(super) fn draw(
    out: &mut impl Write,
    app: &App,
    visible: &[usize],
    (cols, rows): (u16, u16),
) -> io::Result<()> {
    let mut f = Frame {
        buf: Vec::new(),
        w: cols.saturating_sub(1) as usize,
        h: rows as usize,
    };
    queue!(
        f.buf,
        SetBackgroundColor(PAPER),
        MoveTo(0, 0),
        Clear(ClearType::All),
        ResetColor
    )?;
    if f.w < 63 || f.h < 14 {
        f.put(
            0,
            0,
            if app.quitting {
                "q again to discard"
            } else {
                "Resize to 64x14"
            },
            Normal,
        )?;
    } else {
        f.header(app.page, app)?;
        f.browser(app, visible)?;
        if !app.notice.is_empty() {
            f.put(0, f.h - 2, &" ".repeat(f.w), Normal)?;
            f.put(2, f.h - 2, &app.notice, Accent)?;
        }
    }
    out.write_all(&f.buf)?;
    out.flush()
}
// Never print terminal controls from a catalog or a file error.
fn clip(text: &str, width: usize) -> String {
    let mut used = 0;
    text.chars()
        .filter(|c| !c.is_control())
        .take_while(|c| {
            used += c.width().unwrap_or(0);
            used <= width
        })
        .collect()
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for line in text.lines() {
        let mut row = String::new();
        let mut used = 0;
        for c in line.chars().filter(|c| !c.is_control()) {
            let size = c.width().unwrap_or(0);
            if used + size > width {
                lines.push(std::mem::take(&mut row));
                used = 0;
            }
            row.push(c);
            used += size;
        }
        lines.push(row);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_text_uses_display_columns() {
        assert_eq!(clip("A米米诺", 4), "A米");
        assert_eq!(wrap("CD米米诺\n战技", 4), ["CD米", "米诺", "战技"]);
    }

    #[test]
    fn terminal_controls_are_filtered() {
        assert_eq!(clip("甲\x1b\r乙", 4), "甲乙");
        assert_eq!(wrap("甲\x1b\x07乙", 4), ["甲乙"]);
    }
}
