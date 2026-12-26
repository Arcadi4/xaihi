pub(crate) mod diagnostics;
pub(crate) mod effects;
mod render;
mod resources;
use crate::lab::common::command_label;
pub use render::render_analysis;
use resources::Resources;
use std::collections::BTreeMap;
use xaihi_lab::{
    ActionCode, ActionRequirement, EventKind, Frame, SLOT_COUNT, SimInput, SimResult, SlotId,
};

#[derive(Default)]
struct WindowStats {
    opened: u32,
    refreshed: u32,
    consumed: u32,
    expired: u32,
    active: Option<ActiveWindow>,
    consume_delay_sum: u64,
}

#[derive(Default)]
struct EdgeStats {
    opened: u32,
    used: u32,
    expired: u32,
}

struct ActiveWindow {
    until: Frame,
    opened_frame: Frame,
    source: String,
}

type Windows = BTreeMap<(SlotId, ActionCode), (ActionRequirement, WindowStats)>;
type Edges = BTreeMap<(String, SlotId, ActionCode), EdgeStats>;

struct Metrics {
    consumed_ids: Vec<usize>,
    windows: Windows,
    edges: Edges,
    busy: [u64; SLOT_COUNT],
    started: [u32; SLOT_COUNT],
    resources: Resources,
}

fn collect(input: &SimInput<'_>, result: &SimResult) -> Metrics {
    let mut consumed_ids = Vec::new();
    let mut resources = Resources::new(input);
    let mut windows = windows_for_build(input);
    let mut edges = Edges::new();
    let mut busy = [0u64; SLOT_COUNT];
    let mut started = [0u32; SLOT_COUNT];

    for event in &result.events {
        resources.record(&event.kind);
        match &event.kind {
            EventKind::ComboWindowOpened {
                slot,
                action,
                until,
                source_command,
            } => {
                let Some((_, stats)) = windows.get_mut(&(*slot, *action)) else {
                    continue;
                };
                stats.expire(event.frame, &mut edges, *slot, *action);
                let source = command_label(&result.commands[source_command.0]);
                edges
                    .entry((source.clone(), *slot, *action))
                    .or_default()
                    .opened += 1;
                stats.opened += 1;
                stats.refreshed += u32::from(stats.active.is_some());
                stats.active = Some(ActiveWindow {
                    until: *until,
                    opened_frame: event.frame,
                    source,
                });
            }
            EventKind::ActionStarted {
                command,
                slot,
                action,
                action_end,
                ..
            } => {
                if let Some(index) = slot.index() {
                    started[index] += 1;
                    busy[index] += u64::from(
                        action_end
                            .0
                            .min(result.end_frame.0)
                            .saturating_sub(event.frame.0),
                    );
                }
                let Some((_, stats)) = windows.get_mut(&(*slot, *action)) else {
                    continue;
                };
                stats.expire(event.frame, &mut edges, *slot, *action);
                if let Some(window) = stats.active.take() {
                    consumed_ids.push(command.0);
                    stats.consumed += 1;
                    stats.consume_delay_sum += u64::from(event.frame.0 - window.opened_frame.0);
                    edges
                        .entry((window.source, *slot, *action))
                        .or_default()
                        .used += 1;
                }
            }
            _ => {}
        }
    }
    for (&(slot, action), (_, stats)) in &mut windows {
        stats.expire(result.end_frame, &mut edges, slot, action);
    }
    Metrics {
        consumed_ids,
        windows,
        edges,
        busy,
        started,
        resources,
    }
}

fn windows_for_build(input: &SimInput<'_>) -> Windows {
    let mut windows = Windows::new();
    for (index, slot) in input.slots.iter().enumerate() {
        let Some(operator) = slot.operator.and_then(|id| input.program.operator(id)) else {
            continue;
        };
        for code in ActionCode::ALL {
            if let Some(req) = operator.action(code).and_then(|action| action.requirement) {
                windows.insert((SlotId(index as u8), code), (req, WindowStats::default()));
            }
        }
    }
    windows
}

impl WindowStats {
    // Check the exclusive boundary before reopening, consuming or reporting.
    fn expire(&mut self, frame: Frame, edges: &mut Edges, slot: SlotId, action: ActionCode) {
        if let Some(window) = self.active.take_if(|w| w.until <= frame) {
            self.expired += 1;
            edges
                .entry((window.source, slot, action))
                .or_default()
                .expired += 1;
        }
    }
}

#[test]
fn expiry_is_exclusive_and_counted_once() {
    let mut stats = WindowStats {
        active: Some(ActiveWindow {
            until: Frame(12),
            opened_frame: Frame(2),
            source: "M A".into(),
        }),
        ..Default::default()
    };
    let mut edges = Edges::new();
    stats.expire(Frame(11), &mut edges, SlotId(0), ActionCode::E);
    assert!(stats.active.is_some());
    for frame in [12, 13] {
        stats.expire(Frame(frame), &mut edges, SlotId(0), ActionCode::E);
    }
    assert!(stats.active.is_none());
    assert_eq!(stats.expired, 1);
    assert_eq!(edges.values().next().unwrap().expired, 1);
}

pub(crate) fn add_window_facts(
    input: &SimInput<'_>,
    r: &SimResult,
    map: &mut BTreeMap<String, String>,
) {
    for ((slot, action), (_, w)) in collect(input, r).windows {
        let avg = if w.consumed == 0 {
            "-".to_string()
        } else {
            crate::lab::common::fmt_number(w.consume_delay_sum as f64 / f64::from(w.consumed))
        };
        map.insert(
            format!("combo {slot} {action}"),
            format!(
                "opened={} consumed={} expired={} avg-delay={avg}",
                w.opened, w.consumed, w.expired
            ),
        );
    }
}

pub(crate) fn combo_totals(input: &SimInput<'_>, result: &SimResult) -> (u64, u64) {
    collect(input, result)
        .windows
        .values()
        .fold((0, 0), |(used, expired), (_, w)| {
            (used + u64::from(w.consumed), expired + u64::from(w.expired))
        })
}

pub fn consumed_ids(input: &SimInput<'_>, r: &SimResult) -> Vec<usize> {
    collect(input, r).consumed_ids
}
