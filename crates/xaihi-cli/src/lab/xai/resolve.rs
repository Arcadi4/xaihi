use super::*;
pub fn resolve_axis(doc: &AxisDoc, program: &Program) -> Result<ResolvedAxis, Vec<AxisIssue>> {
    let mut issues = Vec::new();
    if let Some(max) = program.team_sp_max {
        if doc.initial_sp > max {
            issues.push(AxisIssue {
                line: 0,
                col: 1,
                message: format!(
                    "initial sp {} exceeds pack team_sp_max {}",
                    doc.initial_sp, max
                ),
            });
        }
    }
    if doc.pack_id != program.pack_id {
        issues.push(AxisIssue {
            line: 0,
            col: 1,
            message: format!(
                "axis selects pack '{}' but loaded pack is '{}'",
                doc.pack_id, program.pack_id
            ),
        });
    }
    let enemy = program.enemy_index(&doc.enemy_id);
    if enemy.is_none() {
        issues.push(AxisIssue {
            line: doc.enemy_line,
            col: doc.enemy_col,
            message: format!("unknown enemy '{}'", doc.enemy_id),
        });
    }
    if doc.enemy_label.is_empty() || !doc.enemy_label.is_ascii() {
        issues.push(AxisIssue {
            line: doc.enemy_line,
            col: doc.enemy_col,
            message: "enemy label must be non-empty ASCII".to_string(),
        });
    }

    for (index, slot) in doc.slots.iter().enumerate() {
        let slot_id = SlotId(index as u8);
        let Some(slot) = slot else {
            continue;
        };
        if program.operator_index(&slot.operator).is_none() {
            issues.push(AxisIssue {
                line: slot.line,
                col: slot.col,
                message: format!("unknown operator '{}' in slot {slot_id}", slot.operator),
            });
        }
        let mut seen_gears = BTreeSet::new();
        for gear in &slot.gears {
            if program.gear_index(gear).is_none() {
                issues.push(AxisIssue {
                    line: slot.line,
                    col: slot.col,
                    message: format!("unknown gear '{gear}' in slot {slot_id}"),
                });
            }
            if !seen_gears.insert(gear) {
                issues.push(AxisIssue {
                    line: slot.line,
                    col: slot.col,
                    message: format!("gear '{gear}' is listed more than once in slot {slot_id}"),
                });
            }
        }
    }

    for (index, energy) in doc.initial_energy.iter().enumerate() {
        if let Some(energy) = energy {
            if doc.slots[index].is_none() {
                issues.push(AxisIssue {
                    line: energy.line,
                    col: energy.col,
                    message: format!(
                        "initial energy is set for empty slot {}",
                        SlotId(index as u8)
                    ),
                });
            }
            if let Some(slot) = &doc.slots[index] {
                if let Some(operator) = program
                    .operator_index(&slot.operator)
                    .and_then(|id| program.operator(id))
                {
                    if let Some(max) = operator.energy_max {
                        if energy.value as f64 > max {
                            issues.push(AxisIssue {
                                line: energy.line,
                                col: energy.col,
                                message: format!(
                                    "initial energy {} exceeds operator '{}' energy_max {}",
                                    energy.value, slot.operator, max
                                ),
                            });
                        }
                    }
                }
            }
        }
    }

    let main = if let Some(main_ref) = &doc.main {
        if main_ref
            .slot
            .index()
            .is_none_or(|index| doc.slots[index].is_none())
        {
            issues.push(AxisIssue {
                line: main_ref.line,
                col: main_ref.col,
                message: format!("main slot {} is not occupied", main_ref.slot),
            });
            None
        } else {
            Some(main_ref.slot)
        }
    } else {
        doc.slots
            .iter()
            .enumerate()
            .find_map(|(index, slot)| slot.as_ref().map(|_| SlotId(index as u8)))
    };
    if main.is_none() {
        issues.push(AxisIssue {
            line: 0,
            col: 1,
            message: "no occupied slot is available as main".to_string(),
        });
    }

    for command in &doc.commands {
        match command.kind {
            SimCommandKind::Action { slot, action } => {
                let Some(index) = slot.index() else {
                    issues.push(AxisIssue {
                        line: command.line,
                        col: command.col,
                        message: format!("invalid slot {slot}"),
                    });
                    continue;
                };
                match doc.slots[index].as_ref() {
                    None => issues.push(AxisIssue {
                        line: command.line,
                        col: command.col,
                        message: format!("command '{}' references empty slot {slot}", command.id),
                    }),
                    Some(slot_def) => {
                        let has_action = program
                            .operator_index(&slot_def.operator)
                            .and_then(|operator| program.operator(operator))
                            .and_then(|def| def.action(action))
                            .is_some();
                        if !has_action {
                            issues.push(AxisIssue {
                                line: command.line,
                                col: command.col,
                                message: format!(
                                    "operator '{}' has no {} action for command '{}'",
                                    slot_def.operator,
                                    action.as_str(),
                                    command.id
                                ),
                            });
                        }
                    }
                }
            }
            SimCommandKind::Switch { target } => {
                if target
                    .index()
                    .is_none_or(|index| doc.slots[index].is_none())
                {
                    issues.push(AxisIssue {
                        line: command.line,
                        col: command.col,
                        message: format!(
                            "switch command '{}' targets empty slot {target}",
                            command.id
                        ),
                    });
                }
            }
        }
    }

    if !issues.is_empty() {
        return Err(issues);
    }
    let Some(main) = main else {
        return Err(issues);
    };
    let Some(enemy) = enemy else {
        return Err(issues);
    };

    let mut slots: [SlotConfig; SLOT_COUNT] = std::array::from_fn(|_| SlotConfig {
        operator: None,
        gears: Vec::new(),
        initial_energy: 0,
    });
    for (index, slot) in doc.slots.iter().enumerate() {
        let Some(slot) = slot else {
            continue;
        };
        let operator: OperatorId = program
            .operator_index(&slot.operator)
            .expect("validated operator");
        let gears = slot
            .gears
            .iter()
            .map(|gear| program.gear_index(gear).expect("validated gear"))
            .collect();
        slots[index] = SlotConfig {
            operator: Some(operator),
            gears,
            initial_energy: doc.initial_energy[index]
                .as_ref()
                .map(|energy| energy.value)
                .unwrap_or(0),
        };
    }

    let commands = doc
        .commands
        .iter()
        .map(|command| SimCommand {
            id: command.id.clone(),
            kind: command.kind,
            trigger: command.trigger,
        })
        .collect();

    Ok(ResolvedAxis {
        explicit_ids: doc.commands.iter().all(|c| c.explicit),
        slots,
        main,
        enemy,
        enemy_label: doc.enemy_label.clone(),
        initial_sp: doc.initial_sp,
        commands,
        end_frame: doc.end,
    })
}
