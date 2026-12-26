use super::*;
fn facts(p: &Program, r: &SimResult) -> BTreeMap<String, String> {
    let mut facts = BTreeMap::new();
    for (index, c) in r.commands.iter().enumerate() {
        facts.insert(format!("position {}", c.id), (index + 1).to_string());
        facts.insert(
            format!("command {}", c.id),
            format!(
                "{} {}",
                command_with_trigger(c),
                outcome_label(r, &c.outcome)
            ),
        );
    }
    let last = r.snapshots.last().unwrap();
    facts.insert("end SP".into(), last.sp.to_string());
    for (i, a) in last.actors.iter().enumerate().filter(|(_, a)| a.occupied) {
        facts.insert(
            format!("end {}.energy", SlotId(i as u8)),
            fmt_number(a.energy),
        );
    }
    let mut counts = BTreeMap::new();
    let mut hits = [0; SLOT_COUNT];
    let mut coverage = BTreeMap::new();
    facts.insert("end HP".into(), fmt_number(last.enemy.hp));
    facts.insert("end poise".into(), fmt_number(last.enemy.poise));
    facts.insert("lost SP".into(), last.sp_lost.to_string());

    for e in &r.events {
        let (cmd, kind, value) = match &e.kind {
            EventKind::Hit {
                command,
                damage,
                modifiers,
                slot,
                ..
            } => {
                hits[slot.index().unwrap()] += 1;
                let mut names = Vec::new();
                for (id, n) in modifiers {
                    let name = &p.status(*id).unwrap().id;
                    *coverage.entry((*slot, name)).or_insert(0) += 1;
                    names.push(format!("{name}x{n}"));
                }
                (
                    *command,
                    "hit",
                    format!(
                        "damage={} modifiers=[{}]",
                        fmt_number(*damage),
                        names.join(",")
                    ),
                )
            }
            EventKind::ResourceChanged {
                scope,
                before,
                after,
                source_command: Some(c),
                ..
            } => {
                let label = match scope {
                    ResourceScope::TeamSp => "SP".to_string(),
                    ResourceScope::ActorEnergy(s) => format!("{s}.energy"),
                };
                (*c, "resource", format!("{label} {before} -> {after}"))
            }
            EventKind::CooldownStarted {
                command,
                ready_frame,
                ..
            } => (*command, "cooldown", format!("ready={ready_frame}")),
            EventKind::ComboWindowOpened {
                source_command,
                slot,
                action,
                until,
            } => (
                *source_command,
                "window",
                format!("{slot} {action} until={until}"),
            ),
            EventKind::StatusChanged {
                source_command: Some(c),
                status,
                target,
                stacks_after,
                expires_at,
                ..
            } => (
                *c,
                "status",
                format!(
                    "{} {} stacks={stacks_after} until={}",
                    crate::lab::common::status_target_label(r, *target),
                    p.status(*status).unwrap().id,
                    expires_at.map_or("-".into(), |f| f.to_string())
                ),
            ),
            _ => continue,
        };
        let n = counts.entry((cmd.0, kind)).or_insert(0);
        *n += 1;
        facts.insert(
            format!("{} {kind}#{n}", r.commands[cmd.0].id),
            format!("f{} {value}", e.frame),
        );
    }
    for ((slot, name), n) in coverage {
        facts.insert(
            format!("coverage {slot} {name}"),
            format!("{n}/{}", hits[slot.index().unwrap()]),
        );
    }
    facts
}

pub(crate) fn diff(cli: &Cli, old: &Path, new: &Path, details: bool) -> Result<(), Failure> {
    let (p, a) = prepare_axis(cli, old)?;
    // Both axes must use the same snapshot, even if a refresh replaces the file.
    let b = crate::lab::resolve_in(&crate::lab::read_axis(cli, new)?, &p, new)?;
    if a.slots != b.slots
        || a.enemy != b.enemy
        || a.enemy_label != b.enemy_label
        || a.initial_sp != b.initial_sp
        || a.main != b.main
        || a.end_frame != b.end_frame
        || a.end_frame.0 == 0
    {
        return Err(Failure::input(
            "comparison requires the same build, initial state, target and duration",
        ));
    }
    if !a.explicit_ids || !b.explicit_ids {
        println!("warning: automatic IDs; alignment may be unreliable");
    }
    println!(
        "pack={} contract={} engine={} expected; simplified damage",
        p.pack_id,
        CONTRACT_VERSION,
        env!("CARGO_PKG_VERSION")
    );
    let compare = |axis| {
        let input = build_input(&p, axis, RandomMode::Expected);
        let result = run_simulation(&input, |f| f.0 + 1 == input.end_frame.0)?;
        let mut map = facts(&p, &result);
        crate::lab::analyze::add_window_facts(&input, &result, &mut map);
        let starts = result
            .commands
            .iter()
            .filter_map(|c| match c.outcome {
                CommandOutcome::Accepted { frame, .. } => Some((c.id.clone(), frame.0)),
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();
        Ok::<_, Failure>((map, starts))
    };
    let (left, old_starts) = compare(a)?;
    let (right, new_starts) = compare(b)?;
    let mut changes = Vec::new();
    for id in old_starts
        .keys()
        .chain(new_starts.keys().filter(|id| !old_starts.contains_key(*id)))
    {
        match (old_starts.get(id), new_starts.get(id)) {
            (Some(a), Some(b)) if a != b => changes.push((
                (*a).min(*b),
                format!("{id} shift={:+}", i64::from(*b) - i64::from(*a)),
            )),
            (Some(a), None) => changes.push((*a, format!("{id} lost start"))),
            (None, Some(b)) => changes.push((*b, format!("{id} gained start"))),
            _ => {}
        }
    }
    if let Some((f, change)) = changes.iter().min() {
        println!("first changed start f{f}: {change}");
    }
    if left == right {
        println!("no semantic differences in compared metrics");
    }
    let mut hidden = 0;
    for key in left
        .keys()
        .chain(right.keys().filter(|k| !left.contains_key(*k)))
    {
        if left.get(key) != right.get(key) {
            if !details
                && [" hit#", " resource#", " cooldown#", " window#", " status#"]
                    .iter()
                    .any(|label| key.contains(label))
            {
                hidden += 1;
                continue;
            }
            println!(
                "{key}: {} -> {}",
                left.get(key).map_or("-", String::as_str),
                right.get(key).map_or("-", String::as_str)
            );
        }
    }
    if hidden > 0 {
        println!("{hidden} event differences omitted; use --details");
    }
    Ok(())
}
