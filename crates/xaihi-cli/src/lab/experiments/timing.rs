use super::*;
fn parse_pair<'a>(text: &'a str, sep: &str) -> Result<(&'a str, u32), Failure> {
    let (left, right) = text
        .split_once(sep)
        .ok_or_else(|| Failure::input(format!("expected two values separated by {sep}")))?;
    Ok((
        left,
        right.parse().map_err(|_| Failure::input("invalid frame"))?,
    ))
}

pub(crate) fn timing(
    input: &SimInput<'_>,
    options: &Options,
    explicit: bool,
) -> Result<(), Failure> {
    if !explicit {
        return Err(Failure::input("timing requires explicit command IDs"));
    }
    let id = options.timing.as_deref().unwrap();
    let (goal, want) = parse_pair(options.goal.as_deref().unwrap(), "=")?;
    let (start, end) = parse_pair(options.range.as_deref().unwrap(), "..")?;
    let start: u32 = start.parse().map_err(|_| Failure::input("invalid start"))?;
    if start > end || end >= input.end_frame.0 || end - start >= 4096 || want >= input.end_frame.0 {
        return Err(Failure::input(
            "invalid timing range or goal; max 4096 frames inside axis",
        ));
    }
    let index = |id: &str| {
        input
            .commands
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| Failure::input(format!("unknown command {id}")))
    };
    let (m, g) = (index(id)?, index(goal)?);
    let CommandTrigger::At(current) = input.commands[m].trigger else {
        return Err(Failure::input("move an at= command, not when=ready"));
    };
    budget(input.end_frame.0, input.commands.len(), end - start + 1)?;
    let buff = options
        .buff
        .as_ref()
        .map(|name| {
            input
                .program
                .status_index(name)
                .ok_or_else(|| Failure::input(format!("unknown status {name}")))
        })
        .transpose()?;
    let limits = &options.limits;
    let static_failure = limits.build(input).1.into_iter().next();
    let mut trial = input.clone();
    let mut spans: Vec<(u32, u32, Option<String>)> = vec![];
    for t in start..=end {
        trial.commands[m].trigger = CommandTrigger::At(Frame(t));
        let r = run_simulation(&trial, |_| false)?;
        let incomplete = if options.complete {
            r.commands
                .iter()
                .find(|c| !finished(&c.outcome, r.end_frame))
        } else {
            None
        };
        let failure = if !matches!(r.commands[m].outcome, CommandOutcome::Accepted { .. }) {
            Some(format!(
                "{id} {}",
                outcome_label(&r, &r.commands[m].outcome)
            ))
        } else if !matches!(r.commands[g].outcome, CommandOutcome::Accepted { frame, .. } if frame.0 == want)
        {
            Some(format!(
                "{goal} {}",
                outcome_label(&r, &r.commands[g].outcome)
            ))
        } else if let Some(c) = incomplete {
            Some(format!(
                "incomplete {} {}",
                c.id,
                outcome_label(&r, &c.outcome)
            ))
        } else if let Some(status) = buff {
            let mut hits = 0;
            let mut covered = 0;
            for e in &r.events {
                if let EventKind::Hit {
                    command, modifiers, ..
                } = &e.kind
                {
                    if command.0 == g {
                        hits += 1;
                        if modifiers.iter().any(|(s, _)| *s == status) {
                            covered += 1;
                        }
                    }
                }
            }
            if !finished(&r.commands[g].outcome, r.end_frame) {
                Some(format!("{goal} incomplete"))
            } else if hits == 0 || hits != covered {
                Some(format!("{goal} coverage={covered}/{hits}"))
            } else {
                None
            }
        } else {
            None
        };
        let failure = failure.or_else(|| {
            if limits.active() {
                static_failure.clone().or_else(|| {
                    crate::lab::planning::Round::single(
                        &r,
                        crate::lab::analyze::combo_totals(&trial, &r).0,
                    )
                    .check(&r, limits)
                    .issues
                    .into_iter()
                    .next()
                })
            } else {
                None
            }
        });
        match spans.last_mut() {
            Some((_, last, reason)) if *reason == failure => *last = t,
            _ => spans.push((t, t, failure)),
        }
    }
    if let Some(name) = &options.buff {
        println!("required buff={name} on every goal hit");
    }
    println!(
        "pack={} expected move={id} current={current} goal={goal}.start={want} complete={} tested={} inclusive [{start},{end}]",
        input.program.pack_id,
        options.complete,
        end - start + 1
    );
    if options.robust {
        let valid = spans.iter().filter(|(_, _, r)| r.is_none());
        if let Some(best) = valid.clone().map(|(a, b, _)| (b - a) / 2).max() {
            for (a, b, _) in valid.filter(|(a, b, _)| (b - a) / 2 == best) {
                println!(
                    "best tested symmetric margin={best} candidates=[{},{}] within requested constraints",
                    a + best,
                    b - best
                );
            }
        }
    }
    for (a, b, reason) in spans {
        if let Some(reason) = reason {
            println!("miss [{a},{b}] {reason}");
        } else {
            print!("pass [{a},{b}] count={}", b - a + 1);
            if (a..=b).contains(&current.0) {
                print!(" tested-slack=-{}/+{}", current.0 - a, b - current.0);
            }
            println!();
        }
    }
    Ok(())
}
