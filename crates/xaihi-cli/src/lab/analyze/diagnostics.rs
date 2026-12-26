use crate::lab::common::{block_reason_label, command_id_label};
use xaihi_lab::*;

pub(crate) fn issues(input: &SimInput<'_>, result: &SimResult) -> Vec<String> {
    let mut lines = Vec::new();
    for (idx, c) in result.commands.iter().enumerate() {
        if let CommandOutcome::Accepted {
            action_end: Some(end),
            ..
        } = c.outcome
        {
            if end > result.end_frame {
                if let (Some(slot), CommandCode::Action(code)) = (c.slot, c.code) {
                    let def = input.slots[slot.index().unwrap()]
                        .operator
                        .and_then(|id| input.program.operator(id))
                        .and_then(|op| op.action(code))
                        .unwrap();
                    let expected: usize = def.segments.iter().map(|s| s.hits.len()).sum();
                    let observed = result
                        .events
                        .iter()
                        .filter(|e| matches!(e.kind,EventKind::Hit{command,..} if command.0==idx))
                        .count();
                    if observed < expected {
                        lines.push(format!("{} truncated hits: {observed}/{expected}", c.id));
                    }
                }
                lines.push(format!(
                    "{} incomplete: planned end={end} beyond {}",
                    c.id, result.end_frame
                ));
            }
            continue;
        }
        let (Some(slot), CommandCode::Action(action)) = (c.slot, c.code) else {
            continue;
        };
        for wait in &result.waits[idx] {
            let BlockReason::OnCooldown { ready_at, .. } = wait.first else {
                continue;
            };
            for e in &result.events {
                if let EventKind::ComboWindowOpened {
                    slot: s,
                    action: a,
                    until,
                    source_command,
                } = e.kind
                {
                    if slot == s
                        && action == a
                        && e.frame < until
                        && wait.start < until
                        && e.frame < wait.until
                        && ready_at >= until
                    {
                        lines.push(format!("{}: {} opened [{},{until}); cooldown ready={ready_at}; window must end >= {} for this cooldown",c.id,command_id_label(result,source_command),e.frame,u64::from(ready_at.0)+1));
                    }
                }
            }
        }
    }
    lines
}

pub(crate) fn waits(result: &SimResult, i: usize) -> String {
    let mut out = String::new();
    for w in &result.waits[i] {
        out.push_str(&format!(
            "  first blocker [{},{}): {}",
            w.start,
            w.until,
            block_reason_label(&w.first)
        ));
        if w.first != w.last {
            out.push_str(&format!(" -> {}", block_reason_label(&w.last)));
        }
        out.push('\n');
    }
    out
}
