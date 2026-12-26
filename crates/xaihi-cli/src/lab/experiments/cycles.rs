use super::*;
pub(crate) struct CycleRun {
    pub result: SimResult,
    prefix: usize,
    start: u32,
    period: u32,
    size: usize,
}

pub(crate) fn run_cycles(
    input: &mut SimInput<'_>,
    n: u32,
    repeat_from: Option<&str>,
) -> Result<CycleRun, Failure> {
    let period = input.end_frame.0;
    if !(2..=100).contains(&n) || input.commands.is_empty() {
        return Err(Failure::input(
            "cycles requires 2..100 rounds and a nonempty axis",
        ));
    }
    budget(period, input.commands.len(), n * n)?;
    let (prefix, start) = if let Some(id) = repeat_from {
        let i = input
            .commands
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| Failure::input("unknown repeat-from command"))?;
        let CommandTrigger::At(start) = input.commands[i].trigger else {
            return Err(Failure::input("repeat-from requires an at= command"));
        };
        if start.0 >= period
            || input.commands[..i]
                .iter()
                .any(|c| matches!(c.trigger,CommandTrigger::At(f) if f>=start))
        {
            return Err(Failure::input("invalid preparation boundary"));
        }
        (i, start.0)
    } else {
        (0, 0)
    };
    let template = input.commands.split_off(prefix);
    let period = period - start;
    let mut releases = vec![Frame(0); prefix];
    input.end_frame = Frame(start + period * n);
    for round in 0..n {
        let offset = period * round;
        for base in &template {
            let mut c = base.clone();
            c.id = format!("{}@{}", base.id, round + 1);
            if let CommandTrigger::At(f) = &mut c.trigger {
                if f.0 < start || f.0 >= start + period {
                    return Err(Failure::input("scheduled command outside cycle"));
                }
                *f = *f + offset;
            }
            releases.push(Frame(start + offset));
            input.commands.push(c);
        }
    }
    let r = run_scheduled(input, releases, |f| {
        f.0 + 1 >= start && (f.0 + 1 - start).is_multiple_of(period)
    })
    .map_err(|e| Failure::internal(e.to_string()))?;
    Ok(CycleRun {
        result: r,
        prefix,
        start,
        period,
        size: template.len(),
    })
}

pub(crate) fn cycles(
    mut input: SimInput<'_>,
    n: u32,
    repeat_from: Option<&str>,
    limits: &crate::lab::planning::Limits,
) -> Result<(), Failure> {
    let CycleRun {
        result: r,
        prefix,
        start,
        period,
        size,
    } = run_cycles(&mut input, n, repeat_from)?;
    println!(
        "pack={} expected prep={start} period={period} rounds={n} continuous queues; finite observation only",
        input.program.pack_id
    );
    let mut previous = input.initial_sp;
    let mut lost_sp = 0;
    let mut lost_energy = [0.; SLOT_COUNT];
    let mut first_failure = None;
    let mut first_shift = None;
    let mut snapshots = r.snapshots.iter();
    if start > 0 {
        let prep = snapshots.next().unwrap();
        previous = prep.sp;
        lost_sp = prep.sp_lost;
        lost_energy = prep.energy_lost;
        println!("preparation end={start} sp={previous}");
        for c in &r.commands[..prefix] {
            if !finished(&c.outcome, Frame(start)) {
                println!(
                    "preparation not complete: {} {}",
                    c.id,
                    outcome_label(&r, &c.outcome)
                );
            }
        }
    }
    if limits.active() {
        report_limits(&input, &r, limits, prefix, start, period, size);
    }
    let initial = previous;
    let mut always_decreasing = true;
    let mut constant = true;
    let mut pending = 0;
    for (i, s) in snapshots.enumerate() {
        let offset = i as u32 * period;
        let end = start + offset + period;
        let phase = input
            .program
            .team_sp_regen
            .as_ref()
            .map(|regen| end % regen.every_frames);
        println!(
            "cycle={} sp={} delta={:+} main={} hp={} poise={} regen-phase={phase:?}",
            i + 1,
            s.sp,
            s.sp - previous,
            s.main,
            fmt_number(s.enemy.hp),
            fmt_number(s.enemy.poise)
        );
        always_decreasing &= s.sp < previous;
        constant &= s.sp == previous;
        previous = s.sp;
        println!("  overflow SP={}", s.sp_lost - lost_sp);
        lost_sp = s.sp_lost;
        for (j, a) in s.actors.iter().enumerate().filter(|(_, a)| a.occupied) {
            print!(
                "  {} energy={} busy={} timers={:?}",
                SlotId(j as u8),
                fmt_number(a.energy),
                a.action
                    .as_ref()
                    .map_or(0, |a| a.action_end.0.saturating_sub(end)),
                a.remaining
            );
            print!(
                " overflow-energy={}",
                fmt_number(s.energy_lost[j] - lost_energy[j])
            );
            lost_energy[j] = s.energy_lost[j];
            for status in &a.statuses {
                print!(
                    " {}x{} remaining={}",
                    input.program.status(status.status).unwrap().id,
                    status.stacks,
                    status.expires_at.0.saturating_sub(end)
                );
            }
            println!();
        }
        for st in &s.enemy.statuses {
            println!(
                "  enemy {}x{} remaining={}",
                input.program.status(st.status).unwrap().id,
                st.stacks,
                st.expires_at.0.saturating_sub(end)
            );
        }
        for j in 0..size {
            let c = &r.commands[prefix + i * size + j];
            if !finished(&c.outcome, Frame(end)) {
                if matches!(
                    c.outcome,
                    CommandOutcome::NeverReady { .. } | CommandOutcome::NotReached { .. }
                ) {
                    pending += 1;
                }
                let issue = format!("{} {}", c.id, outcome_label(&r, &c.outcome));
                first_failure.get_or_insert(issue.clone());
                println!("  failed or crossed boundary: {issue}");
            }
            if let (
                CommandOutcome::Accepted { frame: a, .. },
                CommandOutcome::Accepted { frame: b, .. },
            ) = (&r.commands[prefix + j].outcome, &c.outcome)
            {
                if a.0 != b.0 - offset {
                    first_shift
                        .get_or_insert_with(|| format!("{} start {} -> {}", c.id, a, b.0 - offset));
                }
            }
        }
    }
    let trend = if always_decreasing {
        "declining each round"
    } else if constant {
        "unchanged at boundaries"
    } else {
        "variable"
    };
    println!("SP trend={trend} final unresolved repeated requests={pending}");
    println!(
        "first-start-shift={} first-failure-in-declaration-order={} sp-net={:+} sustainability=unproven",
        first_shift.as_deref().unwrap_or("none"),
        first_failure.as_deref().unwrap_or("none"),
        previous - initial
    );
    Ok(())
}

fn report_limits(
    input: &SimInput<'_>,
    r: &SimResult,
    limits: &crate::lab::planning::Limits,
    prefix: usize,
    start: u32,
    period: u32,
    size: usize,
) {
    let mut consumed = vec![false; r.commands.len()];
    for id in crate::lab::analyze::consumed_ids(input, r) {
        consumed[id] = true;
    }
    let (_, issues) = limits.build(input);
    let mut last = None;
    if prefix > 0 {
        let prep = crate::lab::planning::Round {
            commands: &r.commands[..prefix],
            origin: 0,
            boundary: start,
            suffix: String::new(),
            previous: None,
            used: 0,
        }
        .check(r, &Default::default());
        last = prep.last;
        if !prep.issues.is_empty() {
            println!("constraints preparation FAIL {}", prep.issues.join(", "));
            return;
        }
    }
    for (i, commands) in r.commands[prefix..].chunks_exact(size).enumerate() {
        let origin = start + i as u32 * period;
        let idx = prefix + i * size;
        let used = consumed[idx..idx + size].iter().filter(|x| **x).count() as u64;
        let check = crate::lab::planning::Round {
            commands,
            origin,
            boundary: origin + period,
            suffix: format!("@{}", i + 1),
            previous: last,
            used,
        }
        .check(r, limits);
        last = check.last;
        let reasons = issues
            .iter()
            .chain(&check.issues)
            .cloned()
            .collect::<Vec<_>>();
        if !reasons.is_empty() {
            println!("constraints cycle={} FAIL {}", i + 1, reasons.join(", "));
            break;
        }
        println!("constraints cycle={} PASS", i + 1);
    }
}
