use crate::lab::common::{command_id_label, fmt_number};
use std::collections::BTreeMap;
use std::fmt::Write;
use xaihi_lab::*;

pub(crate) fn gear_rule(p: &Program, gear: &GearDef) -> String {
    let Some(t) = &gear.trigger else {
        return String::new();
    };
    let d = p.status(t.status).expect("validated status");
    let source = if t.ally { "ally" } else { "self" };
    let requires = t
        .requires_status
        .and_then(|id| p.status(id))
        .map_or("-", |s| s.id.as_str());
    let warning = if p.timeline.is_empty() && d.max_stacks > 1 && t.cooldown >= d.duration_frames {
        " (cannot self-stack before expiry)"
    } else {
        ""
    };
    format!(
        "trigger {}: {source} {} hit requires={requires} -> owner {} duration={} cap={} cooldown={} once-per-cast={} flat={} percent={} energy={}{warning}\n",
        gear.id,
        t.action,
        d.id,
        d.duration_frames,
        d.max_stacks,
        t.cooldown,
        t.once_per_cast,
        d.attack_flat,
        d.attack_percent,
        t.energy_gain
    )
}

pub(crate) fn render(
    input: &SimInput<'_>,
    result: &SimResult,
    focus: Option<usize>,
    compact: bool,
) -> String {
    let p = input.program;
    let mut out = String::from(
        "effects: hit-time attack modifiers; simplified damage, not client verified\n",
    );
    let mut eligible = [0; SLOT_COUNT];
    let mut coverage = BTreeMap::new();
    let mut sources = BTreeMap::new();
    let mut removed = BTreeMap::new();
    let selected = focus.and_then(|i| result.commands[i].slot);
    for (i, slot) in input.slots.iter().enumerate() {
        if selected.is_some_and(|slot| slot.index() != Some(i)) {
            continue;
        }
        if let Some(op) = slot.operator {
            let base = p.operator(op).unwrap().attack;
            let static_attack = p.effective_attack(op, &slot.gears).unwrap();
            writeln!(
                out,
                "{} base={} static-gear-delta={} static={}",
                SlotId(i as u8),
                fmt_number(base),
                fmt_number(static_attack - base),
                fmt_number(static_attack)
            )
            .unwrap();
        }
        for gear in &slot.gears {
            let g = p.gear(*gear).unwrap();
            if let Some(t) = &g.trigger {
                let d = p.status(t.status).unwrap();
                if d.attack_flat != 0. || d.attack_percent != 0. {
                    coverage.insert((SlotId(i as u8), t.status), 0);
                }
                if !compact {
                    out.push_str(&gear_rule(p, g));
                }
            }
        }
    }
    let mut hit_count = vec![0; result.commands.len()];
    for e in &result.events {
        match &e.kind {
            EventKind::StatusChanged {
                target,
                status,
                kind,
                stacks_before,
                stacks_after,
                expires_at,
                source_command,
                source_gear,
                ..
            } => {
                let mut source = source_command
                    .map(|c| command_id_label(result, c))
                    .unwrap_or_else(|| "-".into());
                if let Some(gear) = source_gear {
                    write!(source, "/{}", p.gear(*gear).unwrap().id).unwrap();
                }
                if *kind == StatusChangeKind::Consumed {
                    let label = crate::lab::common::status_target_label(result, *target);
                    writeln!(
                        out,
                        "f{} #{} {label} {} consumer={source} consumed={} remaining={stacks_after}",
                        e.frame,
                        e.seq,
                        p.status(*status).unwrap().id,
                        stacks_before - stacks_after
                    )
                    .unwrap();
                } else if !compact {
                    let label = crate::lab::common::status_target_label(result, *target);
                    writeln!(
                    out,
                    "f{} #{} {label} {} {kind:?} stacks={stacks_after} until={} source={source}",
                    e.frame,
                    e.seq,
                    p.status(*status).unwrap().id,
                    expires_at.map_or("-".into(), |f| f.to_string())
                )
                    .unwrap();
                }
                if let StatusTarget::Actor(slot) = target {
                    if *stacks_after == 0 {
                        sources.remove(&(*slot, *status));
                        removed.insert((*slot, *status), (e.frame, *kind));
                    } else {
                        if *kind == StatusChangeKind::Consumed {
                            continue;
                        }
                        sources.insert((*slot, *status), source);
                    }
                }
            }
            EventKind::ReactionTriggered {
                reaction,
                tag,
                consumed,
                result_status,
                result_stacks,
                ..
            } => {
                writeln!(
                    out,
                    "f{} #{} reaction={} tag={tag} used={consumed} result={}x{result_stacks}",
                    e.frame,
                    e.seq,
                    p.reactions[reaction.0].id,
                    p.status(*result_status).unwrap().id
                )
                .unwrap();
            }
            EventKind::Hit {
                slot,
                command,
                segment,
                attack,
                coeff,
                factor,
                modifiers,
                damage,
                ..
            } => {
                if focus.is_some_and(|idx| idx != command.0) {
                    continue;
                }
                let i = slot.index().unwrap();
                eligible[i] += 1;
                hit_count[command.0] += 1;
                let config = &input.slots[i];
                let base = p
                    .effective_attack(config.operator.unwrap(), &config.gears)
                    .unwrap();
                write!(out,"f{} #{} {} {} segment={} hit={} static={} attack={} coeff={} factor={} damage={}",e.frame,e.seq,slot,command_id_label(result,*command),segment+1,hit_count[command.0],fmt_number(base),fmt_number(*attack),coeff,factor,fmt_number(*damage)).unwrap();
                if modifiers.is_empty() {
                    out.push_str(" no-active-attack-modifier");
                }
                for &(owner, id) in coverage.keys() {
                    if owner != *slot || modifiers.iter().any(|(s, _)| *s == id) {
                        continue;
                    }
                    let name = &p.status(id).unwrap().id;
                    if let Some((frame, kind)) = removed.get(&(owner, id)) {
                        write!(out, " missed={name} last-removal={kind:?}@{frame}").unwrap();
                    } else {
                        write!(out, " missed={name} not-yet-applied").unwrap();
                    }
                }
                for (status, n) in modifiers {
                    *coverage.entry((*slot, *status)).or_default() += 1;
                    let def = p.status(*status).unwrap();
                    write!(
                        out,
                        " {}x{} last-source={} flat={} percent={}",
                        def.id,
                        n,
                        sources.get(&(*slot, *status)).map_or("?", String::as_str),
                        def.attack_flat * f64::from(*n),
                        def.attack_percent * f64::from(*n)
                    )
                    .unwrap();
                }
                out.push('\n');
            }
            _ => {}
        }
    }
    for ((owner, id), hits) in coverage {
        let n = eligible[owner.index().unwrap()];
        let ratio = if n == 0 {
            "n/a".into()
        } else {
            format!("{hits}/{n}")
        };
        writeln!(
            out,
            "coverage {owner} {} hits={ratio}",
            p.status(id).unwrap().id
        )
        .unwrap();
    }
    out
}
