use xaihi_lab::{ActionCode, Program};

use crate::lab::action_facts::action_fact_lines;

pub fn render_find(program: &Program, query: &str) -> String {
    let needle = query.to_lowercase();
    let mut rows = Vec::new();
    for operator in &program.operators {
        if contains(&operator.id, &operator.name, &needle) {
            rows.push(vec![
                "operator".to_string(),
                operator.id.clone(),
                operator.name.clone(),
            ]);
        }
    }
    for gear in &program.gear {
        if contains(&gear.id, &gear.name, &needle) {
            rows.push(vec!["gear".to_string(), gear.id.clone(), gear.name.clone()]);
        }
    }
    for set in &program.sets {
        if contains(&set.id, &set.name, &needle) {
            rows.push(vec!["set".to_string(), set.id.clone(), set.name.clone()]);
        }
    }
    if rows.is_empty() {
        return "# no matches\n".to_string();
    }
    table(&["KIND", "ID", "NAME"], &rows)
}

fn contains(id: &str, name: &str, needle: &str) -> bool {
    id.to_lowercase().contains(needle) || name.to_lowercase().contains(needle)
}

pub fn render_list(program: &Program, kind: &str) -> Result<String, String> {
    match kind {
        "operators" => {
            let mut rows = Vec::new();
            for operator in &program.operators {
                let actions: Vec<&str> = ActionCode::ALL
                    .into_iter()
                    .filter(|code| operator.action(*code).is_some())
                    .map(ActionCode::as_str)
                    .collect();
                rows.push(vec![
                    operator.id.clone(),
                    operator.name.clone(),
                    fmt_number(operator.attack),
                    if actions.is_empty() {
                        "-".to_string()
                    } else {
                        actions.join(",")
                    },
                ]);
            }
            Ok(table(&["ID", "NAME", "ATTACK", "ACTIONS"], &rows))
        }
        "gear" => {
            let mut rows = Vec::new();
            for gear in &program.gear {
                let modifiers = if gear.cooldown_deltas.is_empty() {
                    "-".to_string()
                } else {
                    gear.cooldown_deltas
                        .iter()
                        .map(|delta| format!("{}{:+}", delta.action.as_str(), delta.delta_frames))
                        .collect::<Vec<_>>()
                        .join(",")
                };
                rows.push(vec![gear.id.clone(), gear.name.clone(), modifiers]);
            }
            Ok(table(&["ID", "NAME", "COOLDOWN_MODIFIERS"], &rows))
        }
        "sets" => {
            let rows: Vec<Vec<String>> = program
                .sets
                .iter()
                .map(|set| {
                    vec![
                        set.id.clone(),
                        set.name.clone(),
                        if set.members.is_empty() {
                            "-".to_string()
                        } else {
                            set.members.join(",")
                        },
                        if set.effect_summary.is_empty() {
                            "-".to_string()
                        } else {
                            set.effect_summary.clone()
                        },
                    ]
                })
                .collect();
            Ok(table(&["ID", "NAME", "MEMBERS", "EFFECT"], &rows))
        }
        other => Err(format!(
            "unknown data list kind '{other}' (expected operators, gear, or sets)"
        )),
    }
}

pub fn render_show(program: &Program, kind: &str, id: &str) -> Result<String, String> {
    match kind {
        "operator" => {
            let Some(operator_id) = program.operator_index(id) else {
                return Err(format!("unknown operator '{id}'"));
            };
            let Some(operator) = program.operator(operator_id) else {
                return Err(format!("unknown operator '{id}'"));
            };
            let mut out = String::new();
            out.push_str(&format!("operator: {}\n", operator.id));
            out.push_str(&format!("name: {}\n", operator.name));
            if let Some(rarity) = operator.rarity {
                out.push_str(&format!("rarity: {rarity}\n"));
            }
            if let Some(element) = &operator.element {
                out.push_str(&format!("element: {element}\n"));
            }
            if let Some(profession) = &operator.profession {
                out.push_str(&format!("profession: {profession}\n"));
            }
            if let Some(weapon_type) = &operator.weapon_type {
                out.push_str(&format!("weapon-type: {weapon_type}\n"));
            }
            out.push_str(&format!("attack: {}\n", fmt_number(operator.attack)));
            if let Some(max) = operator.energy_max {
                out.push_str(&format!("energy-max: {}\n", fmt_number(max)));
            }
            out.push_str("actions:\n");
            for code in ActionCode::ALL {
                let Some(action) = operator.action(code) else {
                    continue;
                };
                let Some(cooldown) = program.effective_cooldown(operator_id, &[], code) else {
                    continue;
                };
                for line in action_fact_lines(program, action, cooldown, "  ") {
                    out.push_str(&line);
                    out.push('\n');
                }
            }
            append_provenance(&mut out, program);
            Ok(out)
        }
        "gear" => {
            let Some(gear) = program
                .gear_index(id)
                .and_then(|index| program.gear(xaihi_lab::GearId(index.0)))
            else {
                return Err(format!("unknown gear '{id}'"));
            };
            let mut out = String::new();
            out.push_str(&format!("gear: {}\n", gear.id));
            out.push_str(&format!("name: {}\n", gear.name));
            if gear.attack_flat != 0.0 {
                out.push_str(&format!("attack_flat: {}\n", fmt_number(gear.attack_flat)));
            }
            if gear.attack_percent != 0.0 {
                out.push_str(&format!(
                    "attack_percent: {}\n",
                    fmt_number(gear.attack_percent)
                ));
            }
            out.push_str(&crate::lab::analyze::effects::gear_rule(program, gear));
            if gear.cooldown_deltas.is_empty() {
                out.push_str("cooldown_deltas: none\n");
            } else {
                out.push_str("cooldown_deltas:\n");
                for delta in &gear.cooldown_deltas {
                    out.push_str(&format!(
                        "  {} delta={:+}\n",
                        delta.action.as_str(),
                        delta.delta_frames
                    ));
                }
            }
            append_provenance(&mut out, program);
            Ok(out)
        }
        "set" => {
            let Some(set) = program.set_index(id).map(|index| &program.sets[index]) else {
                return Err(format!("unknown set '{id}'"));
            };
            let mut out = String::new();
            out.push_str(&format!("set: {}\n", set.id));
            out.push_str(&format!("name: {}\n", set.name));
            out.push_str(&format!(
                "members: {}\n",
                if set.members.is_empty() {
                    "-".to_string()
                } else {
                    set.members.join(",")
                }
            ));
            out.push_str(&format!(
                "effect: {}\n",
                if set.effect_summary.is_empty() {
                    "-"
                } else {
                    set.effect_summary.as_str()
                }
            ));
            append_provenance(&mut out, program);
            Ok(out)
        }
        other => Err(format!(
            "unknown data show kind '{other}' (expected operator, gear, or set)"
        )),
    }
}

fn append_provenance(out: &mut String, program: &Program) {
    if !program.provenance.is_empty() {
        out.push_str("provenance:\n");
        for line in &program.provenance {
            out.push_str(&format!("  - {line}\n"));
        }
    }
}

fn fmt_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    if value.is_finite() && value.fract() == 0.0 {
        return format!("{value:.0}");
    }
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn table(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut widths: Vec<usize> = headers.iter().map(|header| header.len()).collect();
    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            if index < widths.len() {
                widths[index] = widths[index].max(cell.len());
            }
        }
    }
    let mut out = String::new();
    let header = headers
        .iter()
        .enumerate()
        .map(|(index, header)| format!("{header:<width$}", width = widths[index]))
        .collect::<Vec<_>>()
        .join("  ");
    out.push_str(header.trim_end());
    out.push('\n');
    for row in rows {
        let line = row
            .iter()
            .enumerate()
            .map(|(index, cell)| format!("{cell:<width$}", width = widths[index]))
            .collect::<Vec<_>>()
            .join("  ");
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}
