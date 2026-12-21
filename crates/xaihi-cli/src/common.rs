use xaihi_core::{
    BlockReason, CommandOutcome, CommandResult, CommandTrigger, NotReachedReason, Program,
    RandomMode, SimResult, StatusId, StatusTarget,
};

pub(crate) fn fmt_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    if value.is_finite() && value.fract() == 0.0 {
        return format!("{value:.0}");
    }
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub(crate) fn trigger_label(trigger: CommandTrigger) -> String {
    match trigger {
        CommandTrigger::At(frame) => format!("at={frame}"),
        CommandTrigger::WhenReady => "when=ready".to_string(),
    }
}

pub(crate) fn command_label(command: &CommandResult) -> String {
    match command.code {
        xaihi_core::CommandCode::Action(action) => match command.slot {
            Some(slot) => format!("{} {}", action.as_str(), slot),
            None => action.as_str().to_string(),
        },
        xaihi_core::CommandCode::Switch => match command.target {
            Some(target) => format!("X {target}"),
            None => "X".to_string(),
        },
    }
}

pub(crate) fn command_with_trigger(command: &CommandResult) -> String {
    format!(
        "{} {}",
        command_label(command),
        trigger_label(command.trigger)
    )
}

pub(crate) fn block_reason_label(reason: &BlockReason) -> String {
    match reason {
        BlockReason::InputLocked { until } => format!("INPUT_LOCKED(until={until})"),
        BlockReason::NotMain { main } => format!("NOT_MAIN(main={main})"),
        BlockReason::ActorBusy { action, until } => {
            format!("ACTOR_BUSY(action={action}, until={until})")
        }
        BlockReason::OnCooldown { action, ready_at } => {
            format!("ON_COOLDOWN(action={action}, ready_at={ready_at})")
        }
        BlockReason::ComboNotReady { action } => {
            format!("COMBO_NOT_READY(action={action})")
        }
        BlockReason::InsufficientSp { need, have } => {
            format!("INSUFFICIENT_SP(need={need}, have={have})")
        }
        BlockReason::InsufficientEnergy { need, have } => format!(
            "INSUFFICIENT_ENERGY(need={}, have={})",
            fmt_number(*need),
            fmt_number(*have)
        ),
        BlockReason::ActionUnavailable { slot, action } => {
            format!("ACTION_UNAVAILABLE(slot={slot}, action={action})")
        }
        BlockReason::InvalidTarget { target } => {
            format!("INVALID_TARGET(target={target})")
        }
        BlockReason::AtMissed { scheduled, now } => {
            format!("AT_MISSED(scheduled={scheduled}, now={now})")
        }
    }
}

pub(crate) fn command_id_label(result: &SimResult, command: xaihi_core::CommandId) -> String {
    result
        .commands
        .get(command.0)
        .map(|command| command.id.clone())
        .unwrap_or_else(|| format!("#{}", command.0))
}

pub(crate) fn outcome_label(result: &SimResult, outcome: &CommandOutcome) -> String {
    match outcome {
        CommandOutcome::Accepted { frame, action_end } => match action_end {
            Some(end) => format!("accepted start={frame} end={end}"),
            None => format!("accepted frame={frame}"),
        },
        CommandOutcome::Rejected { frame, reason } => {
            format!("rejected at={frame} reason={}", block_reason_label(reason))
        }
        CommandOutcome::NeverReady { last_reason } => match last_reason {
            Some(reason) => format!("never-ready reason={}", block_reason_label(reason)),
            None => "never-ready reason=NONE".to_string(),
        },
        CommandOutcome::NotReached { reason } => match reason {
            NotReachedReason::BlockedByQueue { blocker } => format!(
                "not-reached blocked-by={}",
                command_id_label(result, *blocker)
            ),
            NotReachedReason::AtAfterEnd { scheduled, end } => {
                format!("not-reached scheduled-at={scheduled} after-end={end}")
            }
            NotReachedReason::NotEvaluated => "not-reached reason=NOT_EVALUATED".to_string(),
        },
    }
}

pub(crate) fn random_label(mode: RandomMode) -> String {
    match mode {
        RandomMode::Expected => "expected".to_string(),
        RandomMode::Seeded(seed) => format!("seeded seed={seed}"),
    }
}

pub(crate) fn status_id_label(program: &Program, status: StatusId) -> String {
    program
        .status(status)
        .map(|def| def.id.to_ascii_uppercase())
        .unwrap_or_else(|| format!("S{}", status.0))
}

pub(crate) fn status_target_label(result: &SimResult, target: StatusTarget) -> String {
    match target {
        StatusTarget::Actor(slot) => slot.to_string(),
        StatusTarget::Enemy => result.enemy_label.clone(),
    }
}
