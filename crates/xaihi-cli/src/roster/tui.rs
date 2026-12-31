//! Keyboard UI. Inventory, team sheets and axis checks use the same paths as the CLI.
mod library;
mod project;
mod replay;
mod skills;
mod view;

use super::Roster;
use super::{Failure, View, inventory, read, sheet};
use crossterm::{
    cursor::{Hide, Show},
    event::{
        self, Event,
        KeyCode::{self, *},
        KeyEventKind, KeyModifiers,
    },
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    collections::BTreeSet,
    io::{self, IsTerminal},
    path::Path,
};

use inventory::Profile;

#[derive(Clone, Copy, PartialEq, Default)]
enum Page {
    #[default]
    Roster,
    Teams,
    Axes,
}

#[derive(Default)]
struct Item {
    label: String,
    details: Vec<skills::Skill>,
    source: String,
    location: String,
    plan: Option<library::Team>,
    report: Option<Box<replay::Report>>,
    error: String,
}

#[derive(Default)]
struct App {
    page: Page,
    cards: Vec<Item>,
    files: Vec<Item>,
    saved: Option<Profile>,
    held: Profile,
    roster_error: String,
    needs_init: bool,
    filter: usize,
    columns: usize,
    search: String,
    typing: bool,
    index: usize,
    detail: bool,
    skill: usize,
    scroll: usize,
    frames: bool,
    round: u32,
    viewport: replay::Viewport,
    quitting: bool,
    notice: String,
}

struct Screen;
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

pub(crate) fn run(bundle: Option<&Path>, source: Option<&Path>) -> Result<(), Failure> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(Failure::input("请在交互式终端运行 xaihi"));
    }
    let mut app = App {
        frames: true,
        ..Default::default()
    };
    app.needs_init = bundle.is_none()
        && matches!(
            crate::refresh::cache_for_read()
                .join("roster.json")
                .try_exists(),
            Ok(false)
        );
    let roster = if app.needs_init {
        None
    } else {
        match read(bundle, None, View::Sheet) {
            Ok(data) => {
                app.load_cards(&data, bundle);
                Some(data)
            }
            Err(e) => {
                app.roster_error = if bundle.is_some() {
                    "无法打开离线包。请检查 --bundle 路径和文件格式。".into()
                } else {
                    e.message
                };
                None
            }
        }
    };
    app.interact(roster, bundle, source)
        .map_err(|e| Failure::input(e.to_string()))
}

impl App {
    fn load_cards(&mut self, data: &Roster, bundle: Option<&Path>) {
        self.roster_error.clear();
        self.needs_init = false;
        let source = bundle.and_then(|path| super::XaipPackSource::open(path).ok());
        self.cards = skills::operators(data, source.as_ref());
        match inventory::snapshot(&self.known()) {
            Ok(saved) => {
                self.held = saved.clone().unwrap_or_default();
                self.saved = saved;
            }
            Err(e) => self.roster_error = e.message,
        }
    }
    fn setup_visible(&self) -> bool {
        self.page == Page::Roster
            && self.cards.is_empty()
            && (self.needs_init || !self.roster_error.is_empty())
    }

    fn known(&self) -> BTreeSet<&str> {
        self.cards.iter().map(|c| c.label.as_str()).collect()
    }
    fn changes(&self) -> usize {
        self.saved.as_ref().map_or(self.held.len(), |s| {
            s.keys().filter(|k| !self.held.contains_key(*k)).count()
                + self
                    .held
                    .iter()
                    .filter(|(k, v)| s.get(*k) != Some(*v))
                    .count()
        })
    }
    fn items(&self) -> &[Item] {
        if self.page == Page::Roster {
            &self.cards
        } else {
            &self.files
        }
    }
    fn visible(&self) -> Vec<usize> {
        self.items()
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                (self.page != Page::Roster
                    || self.filter == 0
                    || self.held.contains_key(&item.label) == (self.filter == 1))
                    && (item.label.contains(&self.search)
                        || item.source.contains(&self.search)
                        || (item.source.is_empty()
                            && item.plan.as_ref().is_some_and(|p| p.matches(&self.search)))
                        || item
                            .report
                            .as_ref()
                            .and_then(|r| r.axis.timeline.as_ref())
                            .is_some_and(|t| {
                                t.actors.iter().any(|a| a.name.contains(&self.search))
                            })
                        || item.details.iter().any(|s| {
                            s.title.contains(&self.search)
                                || s.branches.iter().any(|b| b.id.contains(&self.search))
                        }))
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn open(&mut self, page: Page) {
        self.page = page;
        self.scroll = 0;
        self.skill = 0;
        self.index = 0;
        self.round = 0;
        self.viewport = Default::default();
        self.search.clear();

        self.detail = false;
        if page != Page::Roster {
            self.files = library::list(page).unwrap_or_else(|e| {
                self.notice = e.to_string();
                Vec::new()
            });
        }
    }
    fn interact(
        &mut self,
        mut roster: Option<Roster>,
        bundle: Option<&Path>,
        source: Option<&Path>,
    ) -> io::Result<()> {
        terminal::enable_raw_mode()?;
        let _guard = Screen;
        let mut out = io::stdout();
        execute!(out, EnterAlternateScreen, Hide)?;
        loop {
            let visible = self.visible();
            self.index = self.index.min(visible.len().saturating_sub(1));
            if self.page != Page::Roster
                && let Some(&id) = visible.get(self.index)
            {
                library::preview(&mut self.files[id], roster.as_ref(), &self.cards);
            }
            let size = terminal::size()?;
            self.columns = view::columns(size.0.saturating_sub(1) as usize);
            view::draw(&mut out, self, &visible, size)?;
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind == KeyEventKind::Release {
                continue;
            }
            self.notice.clear();
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
            let quit = ctrl && key.code == Char('c');
            if self.quitting {
                if quit || key.code == Char('q') {
                    break;
                }
                self.quitting = false;
                continue;
            }
            if self.typing && !quit {
                match key.code {
                    Enter => self.typing = false,
                    Esc => {
                        self.search.clear();
                        self.typing = false;
                    }
                    code => type_char(&mut self.search, code, ctrl),
                }
                self.index = 0;
                self.round = 0;
                self.viewport = Default::default();
                self.skill = 0;
                self.scroll = 0;
                continue;
            }
            if self.setup_visible() {
                if key.code == Char('i')
                    && !ctrl
                    && self.needs_init
                    && key.kind == KeyEventKind::Press
                {
                    self.notice = "正在准备图鉴，请稍候…".into();
                    view::draw(&mut out, self, &visible, size)?;
                    self.scroll = 0;
                    self.notice.clear();
                    match crate::refresh::prepare(false, false) {
                        Ok(data) => {
                            self.load_cards(&data, None);
                            roster = Some(data);
                        }
                        Err(e) => self.roster_error = e.message,
                    }
                    continue;
                }
                if !quit && !matches!(key.code, Char('1' | '2' | '3' | 'q') | PageUp | PageDown) {
                    continue;
                }
            }
            let current = visible.get(self.index).copied();
            if self.page == Page::Axes
                && key.code == Char('e')
                && !ctrl
                && let Some(i) = current
            {
                if key.kind != KeyEventKind::Repeat {
                    self.notice = "正在导出 Endaxis 项目…".into();
                    view::draw(&mut out, self, &visible, size)?;
                    self.notice = project::export(&self.files[i], bundle, source)
                        .unwrap_or_else(|e| format!("导出失败  {e}"));
                }
                continue;
            }
            if self.key(if quit { Char('q') } else { key.code }, current) {
                break;
            }
        }
        Ok(())
    }

    fn key(&mut self, key: KeyCode, current: Option<usize>) -> bool {
        let roster = self.page == Page::Roster;
        if self.page == Page::Axes
            && let Some(r) = current.and_then(|i| self.files[i].scene())
            && self
                .viewport
                .navigate(key, &r, &mut self.round, &mut self.skill)
        {
            self.scroll = 0;
            return false;
        }
        let grid = roster && !self.detail;
        let step = if grid { self.columns.max(1) } else { 1 };
        match key {
            Char('q') => {
                if self.changes() == 0 {
                    return true;
                }
                self.quitting = true;
            }
            Char('1') => self.open(Page::Roster),
            Char('2') => self.open(Page::Teams),
            Char('3') => self.open(Page::Axes),
            Char('/') => {
                self.typing = true;
                self.detail = false;
            }
            Esc if self.detail => self.detail = false,
            Esc if !self.search.is_empty() => {
                self.search.clear();
                self.index = 0;
                self.round = 0;
                self.viewport = Default::default();
            }
            Tab if self.page == Page::Axes => {
                self.frames = !self.frames;
                return false;
            }
            Tab if !grid && self.page != Page::Axes && current.is_some() => {
                let n = if roster {
                    self.cards[current.unwrap()].details.len().max(1)
                } else {
                    4
                };
                self.skill = (self.skill + 1) % n;
                self.scroll = 0;
                return false;
            }
            Tab if roster => {
                self.filter = (self.filter + 1) % 3;
                self.detail = false;
                self.index = 0;
                self.round = 0;
                self.viewport = Default::default();
            }
            Up | Char('k') if self.index >= step => self.index -= step,
            Left | Char('h') if grid => self.index = self.index.saturating_sub(1),
            Right | Char('l') if grid => self.index = self.index.saturating_add(1),
            Down | Char('j') if !grid || (self.index / step + 1) * step < self.visible().len() => {
                self.index = self.index.saturating_add(step)
            }
            Left | Right if self.page != Page::Axes && current.is_some() => {
                let n = if roster {
                    self.cards[current.unwrap()].details.len().max(1)
                } else {
                    4
                };
                self.skill = (self.skill + if key == Left { n - 1 } else { 1 }) % n;
                self.detail = roster;
                self.scroll = 0;
                return false;
            }
            PageDown | Right => {
                self.scroll = self.scroll.saturating_add(1);
                return false;
            }
            PageUp | Left => {
                self.scroll = self.scroll.saturating_sub(1);
                return false;
            }
            Char('s') if roster && self.changes() > 0 => {
                match inventory::commit(&self.known(), self.saved.as_ref(), &self.held) {
                    Ok(names) => {
                        self.held = names.clone();
                        self.saved = Some(names);
                        self.notice = "名单已保存".into()
                    }
                    Err(e) => self.notice = e.message,
                }
            }
            Char('p') if roster => {
                if let Some(i) = current
                    && self.roster_error.is_empty()
                {
                    if let Some(p) = self.held.get_mut(&self.cards[i].label) {
                        *p = match *p {
                            None => Some(0),
                            Some(5) => None,
                            Some(n) => Some(n + 1),
                        };
                    } else {
                        self.notice = "先按空格设为持有，再按 p 设置潜能".into();
                    }
                }
                return false;
            }
            Char(' ') if roster => {
                if let Some(i) = current {
                    let name = &self.cards[i].label;
                    if self.roster_error.is_empty() && self.held.remove(name).is_none() {
                        self.held.insert(
                            name.clone(),
                            self.saved
                                .as_ref()
                                .and_then(|s| s.get(name).copied().flatten()),
                        );
                    }
                }
            }
            Enter if roster && current.is_some() => self.detail = !self.detail,
            _ => return false,
        }
        self.skill = 0;
        self.round = 0;
        self.viewport = Default::default();
        self.scroll = 0;
        false
    }
}

fn type_char(input: &mut String, key: KeyCode, ctrl: bool) {
    match key {
        Backspace => {
            input.pop();
        }
        Char('u') if ctrl => input.clear(),
        Char(c) if !ctrl && !c.is_control() => input.push(c),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_only_switches_units() {
        let mut app = App {
            page: Page::Axes,
            ..Default::default()
        };
        app.key(Tab, None);
        assert!(app.frames);
        app.key(Enter, None);
        assert!(!app.detail);
    }

    #[test]
    fn grid_moves_by_rows_and_cycles_ownership_filters() {
        let mut app = App {
            columns: 4,
            ..Default::default()
        };
        app.cards = (0..9)
            .map(|i| Item {
                label: i.to_string(),
                ..Default::default()
            })
            .collect();
        app.key(Right, Some(0));
        app.key(Up, Some(1));
        assert_eq!(app.index, 1);
        app.key(Down, Some(1));
        assert_eq!(app.index, 5);
        app.key(Char(' '), Some(5));
        app.key(Tab, None);
        assert_eq!(app.visible(), [5]);
        app.key(Tab, None);
        assert_eq!(app.visible(), [0, 1, 2, 3, 4, 6, 7, 8]);
        app.key(Tab, None);
        assert_eq!(app.visible().len(), 9);
    }
    #[test]
    fn unset_and_zero_are_distinct_and_toggling_restores_saved_potential() {
        let profile = Profile::from([("甲".into(), Some(5))]);
        let mut app = App {
            cards: vec![Item {
                label: "甲".into(),
                ..Default::default()
            }],
            saved: Some(profile.clone()),
            held: profile,
            ..Default::default()
        };
        app.key(Char('p'), Some(0));
        assert_eq!(app.held["甲"], None);
        assert_eq!(app.changes(), 1);
        app.key(Char('p'), Some(0));
        assert_eq!(app.held["甲"], Some(0));
        app.key(Char(' '), Some(0));
        assert!(app.held.is_empty());
        app.key(Char(' '), Some(0));
        assert_eq!(app.changes(), 0);
    }

    #[test]
    fn quitting_with_edits_requires_confirmation() {
        let mut app = App::default();
        app.held.insert("甲".into(), None);
        assert!(!app.key(Char('q'), None));
        assert!(app.quitting);
    }
}
