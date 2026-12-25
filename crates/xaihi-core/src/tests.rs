use std::collections::BTreeSet;

use crate::*;

fn timeline() -> ClockDomain {
    ClockDomain::Timeline
}

fn action(
    code: ActionCode,
    cooldown_frames: u32,
    cost_sp: i64,
    cost_energy: i64,
    segments: Vec<SegmentDef>,
) -> ActionDef {
    ActionDef {
        code,
        note: None,
        requirement: None,
        clock: timeline(),
        cooldown_clock: timeline(),
        cooldown_frames,
        cost_sp,
        cost_energy: cost_energy as f64,
        segments,
    }
}

fn segment(duration: u32, hits: Vec<HitDef>) -> SegmentDef {
    SegmentDef { duration, hits }
}

fn hit(at: u32, coeff: f64) -> HitDef {
    HitDef {
        at,
        coeff,
        poise: 0.0,
        sp_gain: 0,
        energy_gain: 0.0,
        team_energy_gain: 0.0,
        crit: None,
        consume_enemy: None,
        statuses: Vec::new(),
        final_strike: false,
    }
}

fn test_operator(id: &str, actions: Vec<ActionDef>) -> OperatorDef {
    let mut slots: Vec<Option<ActionDef>> = (0..ACTION_COUNT).map(|_| None).collect();
    for action in actions {
        let index = action.code.index();
        slots[index] = Some(action);
    }
    OperatorDef {
        id: id.to_string(),
        name: id.to_ascii_uppercase(),
        rarity: None,
        element: None,
        profession: None,
        weapon_type: None,
        attack: 100.0,
        energy_max: None,
        actions: slots,
    }
}

fn status(
    id: &str,
    tags: &[&str],
    max_stacks: u32,
    stack_policy: StackPolicy,
    duration_frames: u32,
) -> StatusDef {
    StatusDef {
        attack_flat: 0.,
        attack_percent: 0.,
        id: id.to_string(),
        name: id.to_ascii_uppercase(),
        tags: tags.iter().map(|tag| tag.to_string()).collect(),
        max_stacks,
        stack_policy,
        duration_frames,
        clock: timeline(),
    }
}

fn test_program(
    operators: Vec<OperatorDef>,
    statuses: Vec<StatusDef>,
    reactions: Vec<ReactionDef>,
    gear: Vec<GearDef>,
) -> Program {
    Program {
        pack_id: "unit".to_string(),
        fps: 30,
        operators,
        statuses,
        reactions,
        gear,
        enemies: vec![EnemyDef {
            id: "dummy".to_string(),
            name: "Dummy".to_string(),
            hp: 1000.0,
            poise: 100.0,
        }],
        sets: Vec::new(),
        team_sp_max: None,
        team_sp_regen: None,
        timeline: vec![],
        provenance: Vec::new(),
    }
}

fn slot_for(operator: Option<usize>) -> SlotConfig {
    SlotConfig {
        operator: operator.map(OperatorId),
        gears: Vec::new(),
        initial_energy: 0,
    }
}

fn make_slots(first: Option<usize>, second: Option<usize>) -> [SlotConfig; SLOT_COUNT] {
    [
        slot_for(first),
        slot_for(second),
        slot_for(None),
        slot_for(None),
    ]
}

fn cmd(id: &str, kind: SimCommandKind, trigger: CommandTrigger) -> SimCommand {
    SimCommand {
        id: id.to_string(),
        kind,
        trigger,
    }
}

fn run_sim(
    program: &Program,
    slots: [SlotConfig; SLOT_COUNT],
    main: SlotId,
    commands: Vec<SimCommand>,
    end: u32,
    initial_sp: i64,
    random: RandomMode,
) -> SimResult {
    let input = SimInput {
        program,
        slots,
        main,
        enemy: EnemyId(0),
        enemy_label: "E1".to_string(),
        initial_sp,
        commands,
        end_frame: Frame(end),
        random,
    };
    run(&input).expect("test simulation should succeed")
}

fn command<'a>(result: &'a SimResult, id: &str) -> &'a CommandResult {
    result
        .commands
        .iter()
        .find(|command| command.id == id)
        .expect("command exists")
}

fn outcome<'a>(result: &'a SimResult, id: &str) -> &'a CommandOutcome {
    &command(result, id).outcome
}

fn basic_m() -> ActionDef {
    action(ActionCode::M, 0, 0, 0, vec![segment(10, vec![hit(5, 1.0)])])
}

fn basic_c() -> ActionDef {
    action(ActionCode::C, 0, 1, 0, vec![segment(6, vec![hit(2, 0.5)])])
}

#[test]
fn main_controls_queue_switch_and_nonmain_concurrency() {
    let program = test_program(
        vec![
            test_operator("alpha", vec![basic_m(), basic_c()]),
            test_operator("beta", vec![basic_m(), basic_c()]),
        ],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let commands = vec![
        cmd(
            "m_a",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::M,
            },
            CommandTrigger::At(Frame(0)),
        ),
        cmd(
            "c_a",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::C,
            },
            CommandTrigger::WhenReady,
        ),
        cmd(
            "m_b_bad",
            SimCommandKind::Action {
                slot: SlotId(1),
                action: ActionCode::M,
            },
            CommandTrigger::At(Frame(0)),
        ),
        cmd(
            "c_b",
            SimCommandKind::Action {
                slot: SlotId(1),
                action: ActionCode::C,
            },
            CommandTrigger::At(Frame(0)),
        ),
        cmd(
            "x_b",
            SimCommandKind::Switch { target: SlotId(1) },
            CommandTrigger::At(Frame(1)),
        ),
        cmd(
            "m_b_ok",
            SimCommandKind::Action {
                slot: SlotId(1),
                action: ActionCode::M,
            },
            CommandTrigger::WhenReady,
        ),
    ];

    let result = run_sim(
        &program,
        make_slots(Some(0), Some(1)),
        SlotId(0),
        commands,
        20,
        5,
        RandomMode::Expected,
    );

    assert_eq!(
        outcome(&result, "m_a"),
        &CommandOutcome::Accepted {
            frame: Frame(0),
            action_end: Some(Frame(10)),
        }
    );
    assert_eq!(
        outcome(&result, "c_a"),
        &CommandOutcome::Accepted {
            frame: Frame(10),
            action_end: Some(Frame(16)),
        }
    );
    assert_eq!(
        outcome(&result, "m_b_bad"),
        &CommandOutcome::Rejected {
            frame: Frame(0),
            reason: BlockReason::NotMain { main: SlotId(0) },
        }
    );
    assert_eq!(
        outcome(&result, "c_b"),
        &CommandOutcome::Accepted {
            frame: Frame(0),
            action_end: Some(Frame(6)),
        }
    );
    assert_eq!(
        outcome(&result, "x_b"),
        &CommandOutcome::Accepted {
            frame: Frame(1),
            action_end: None,
        }
    );
    assert_eq!(
        outcome(&result, "m_b_ok"),
        &CommandOutcome::Accepted {
            frame: Frame(6),
            action_end: Some(Frame(16)),
        }
    );

    let frame1 = &result.snapshots[1];
    assert_eq!(frame1.main, SlotId(1));
    assert_eq!(
        frame1.actors[0].action.as_ref().map(|a| a.code),
        Some(ActionCode::M)
    );
    assert_eq!(
        frame1.actors[1].action.as_ref().map(|a| a.code),
        Some(ActionCode::C)
    );

    let frame6 = &result.snapshots[6];
    assert_eq!(
        frame6.actors[0].action.as_ref().map(|a| a.code),
        Some(ActionCode::M)
    );
    assert_eq!(
        frame6.actors[1].action.as_ref().map(|a| a.code),
        Some(ActionCode::M)
    );

    let frame10 = &result.snapshots[10];
    assert_eq!(
        frame10.actors[0].action.as_ref().map(|a| a.code),
        Some(ActionCode::C)
    );
    assert_eq!(
        frame10.actors[1].action.as_ref().map(|a| a.code),
        Some(ActionCode::M)
    );
}

#[test]
fn cooldown_starts_at_action_start_and_clears_before_input() {
    let c = action(ActionCode::C, 10, 0, 0, vec![segment(4, Vec::new())]);
    let program = test_program(
        vec![test_operator("alpha", vec![c])],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let commands = vec![
        cmd(
            "c0",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::C,
            },
            CommandTrigger::At(Frame(0)),
        ),
        cmd(
            "c1",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::C,
            },
            CommandTrigger::WhenReady,
        ),
    ];
    let result = run_sim(
        &program,
        make_slots(Some(0), None),
        SlotId(0),
        commands,
        14,
        0,
        RandomMode::Expected,
    );

    assert_eq!(
        outcome(&result, "c0"),
        &CommandOutcome::Accepted {
            frame: Frame(0),
            action_end: Some(Frame(4)),
        }
    );
    assert_eq!(
        outcome(&result, "c1"),
        &CommandOutcome::Accepted {
            frame: Frame(10),
            action_end: Some(Frame(14)),
        }
    );

    let cooldown_started = result.events.iter().find_map(|event| {
        if let EventKind::CooldownStarted {
            slot,
            action,
            base_frames,
            delta_frames,
            ready_frame,
            command,
        } = &event.kind
        {
            (*slot == SlotId(0)
                && *action == ActionCode::C
                && *base_frames == 10
                && *delta_frames == 0
                && *ready_frame == Frame(10)
                && *command == CommandId(0))
            .then_some(event.frame)
        } else {
            None
        }
    });
    assert_eq!(cooldown_started, Some(Frame(0)));

    let ready_position = result
        .events
        .iter()
        .position(|event| {
            matches!(
                &event.kind,
                EventKind::CooldownReady {
                    slot: SlotId(0),
                    action: ActionCode::C,
                    command: CommandId(0),
                }
            ) && event.frame == Frame(10)
        })
        .expect("cooldown ready event");
    let second_start_position = result
        .events
        .iter()
        .position(|event| {
            matches!(
                &event.kind,
                EventKind::ActionStarted {
                    command: CommandId(1),
                    slot: SlotId(0),
                    action: ActionCode::C,
                    ..
                }
            )
        })
        .expect("second action start");
    assert!(ready_position < second_start_position);
    assert!(result.snapshots[9].actors[0].action.is_none());
    assert_eq!(
        result.snapshots[10].actors[0]
            .action
            .as_ref()
            .map(|a| a.code),
        Some(ActionCode::C)
    );
}

#[test]
fn status_stacks_refresh_expire_and_fixed_reaction() {
    let statuses = vec![
        status("el", &["attach"], 2, StackPolicy::Stack, 10),
        status("rx", &[], 1, StackPolicy::Refresh, 10),
    ];
    let reactions = vec![ReactionDef {
        id: "r1".to_string(),
        trigger_tag: "attach".to_string(),
        threshold: 2,
        consume: 2,
        result_status: StatusId(1),
        result_stacks: 1,
    }];
    let mut e_hit = hit(0, 0.0);
    e_hit.statuses.push(StatusApplyDef {
        status: StatusId(0),
        stacks: 1,
        target: EffectTarget::Enemy,
    });
    let e = action(ActionCode::E, 0, 0, 0, vec![segment(2, vec![e_hit])]);
    let program = test_program(
        vec![test_operator("alpha", vec![e])],
        statuses,
        reactions,
        Vec::new(),
    );
    let commands: Vec<SimCommand> = [0u32, 2, 4, 6, 8]
        .into_iter()
        .enumerate()
        .map(|(index, frame)| {
            cmd(
                &format!("e{index}"),
                SimCommandKind::Action {
                    slot: SlotId(0),
                    action: ActionCode::E,
                },
                CommandTrigger::At(Frame(frame)),
            )
        })
        .collect();
    let result = run_sim(
        &program,
        make_slots(Some(0), None),
        SlotId(0),
        commands,
        20,
        0,
        RandomMode::Expected,
    );

    for (index, frame) in [0u32, 2, 4, 6, 8].into_iter().enumerate() {
        assert_eq!(
            outcome(&result, &format!("e{index}")),
            &CommandOutcome::Accepted {
                frame: Frame(frame),
                action_end: Some(Frame(frame + 2)),
            }
        );
    }

    assert_eq!(
        result
            .events
            .iter()
            .filter(|event| matches!(&event.kind, EventKind::ReactionTriggered { .. }))
            .count(),
        2
    );

    let has_refresh = result.events.iter().any(|event| {
        if let EventKind::StatusChanged {
            target,
            status,
            kind,
            stacks_before,
            stacks_after,
            expires_at,
            ..
        } = &event.kind
        {
            event.frame == Frame(6)
                && *target == StatusTarget::Enemy
                && *status == StatusId(1)
                && *kind == StatusChangeKind::Refreshed
                && *stacks_before == 1
                && *stacks_after == 1
                && *expires_at == Some(Frame(16))
        } else {
            false
        }
    });
    assert!(has_refresh);

    let has_rx_expiry = result.events.iter().any(|event| {
        matches!(
            &event.kind,
            EventKind::StatusChanged {
                target: StatusTarget::Enemy,
                status: StatusId(1),
                kind: StatusChangeKind::Expired,
                ..
            }
        ) && event.frame == Frame(16)
    });
    assert!(has_rx_expiry);

    let has_el_expiry = result.events.iter().any(|event| {
        matches!(
            &event.kind,
            EventKind::StatusChanged {
                target: StatusTarget::Enemy,
                status: StatusId(0),
                kind: StatusChangeKind::Expired,
                ..
            }
        ) && event.frame == Frame(18)
    });
    assert!(has_el_expiry);

    let has_status = |frame: usize, status: StatusId| {
        result.snapshots[frame]
            .enemy
            .statuses
            .iter()
            .any(|active| active.status == status)
    };
    assert!(has_status(15, StatusId(1)));
    assert!(!has_status(16, StatusId(1)));
    assert!(has_status(17, StatusId(0)));
    assert!(!has_status(18, StatusId(0)));
}

fn first_hit(result: &SimResult) -> (f64, Option<bool>) {
    result
        .events
        .iter()
        .find_map(|event| {
            if let EventKind::Hit { damage, crit, .. } = &event.kind {
                Some((*damage, *crit))
            } else {
                None
            }
        })
        .expect("hit event")
}

#[test]
fn expected_and_seeded_are_reproducible() {
    let mut crit_hit = hit(0, 1.0);
    crit_hit.crit = Some(CritSpec {
        rate: 0.5,
        damage: 1.0,
    });
    let c = action(ActionCode::C, 0, 0, 0, vec![segment(1, vec![crit_hit])]);
    let program = test_program(
        vec![test_operator("alpha", vec![c])],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let make_commands = || {
        vec![cmd(
            "c",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::C,
            },
            CommandTrigger::At(Frame(0)),
        )]
    };

    let expected = run_sim(
        &program,
        make_slots(Some(0), None),
        SlotId(0),
        make_commands(),
        2,
        0,
        RandomMode::Expected,
    );
    assert_eq!(first_hit(&expected), (150.0, None));

    let seeded_a = run_sim(
        &program,
        make_slots(Some(0), None),
        SlotId(0),
        make_commands(),
        2,
        0,
        RandomMode::Seeded(7),
    );
    let seeded_b = run_sim(
        &program,
        make_slots(Some(0), None),
        SlotId(0),
        make_commands(),
        2,
        0,
        RandomMode::Seeded(7),
    );
    assert_eq!(seeded_a, seeded_b);
    let (damage, crit) = first_hit(&seeded_a);
    assert!(crit.is_some());
    assert_eq!(damage, if crit == Some(true) { 200.0 } else { 100.0 });

    let mut observed = BTreeSet::new();
    for seed in 0..64u64 {
        let result = run_sim(
            &program,
            make_slots(Some(0), None),
            SlotId(0),
            make_commands(),
            2,
            0,
            RandomMode::Seeded(seed),
        );
        observed.insert(first_hit(&result).1.expect("seeded crit flag"));
    }
    assert!(observed.contains(&true));
    assert!(observed.contains(&false));
}

#[test]
fn when_ready_waits_for_cooldown_and_passed_at_is_missed() {
    let c = action(ActionCode::C, 5, 0, 0, vec![segment(2, Vec::new())]);
    let e = action(ActionCode::E, 0, 0, 0, vec![segment(1, Vec::new())]);
    let program = test_program(
        vec![test_operator("alpha", vec![c, e])],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let commands = vec![
        cmd(
            "c0",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::C,
            },
            CommandTrigger::At(Frame(0)),
        ),
        cmd(
            "c1",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::C,
            },
            CommandTrigger::WhenReady,
        ),
        cmd(
            "e_late",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::E,
            },
            CommandTrigger::At(Frame(3)),
        ),
    ];
    let result = run_sim(
        &program,
        make_slots(Some(0), None),
        SlotId(0),
        commands,
        10,
        0,
        RandomMode::Expected,
    );

    assert_eq!(
        outcome(&result, "c0"),
        &CommandOutcome::Accepted {
            frame: Frame(0),
            action_end: Some(Frame(2)),
        }
    );
    assert_eq!(
        outcome(&result, "c1"),
        &CommandOutcome::Accepted {
            frame: Frame(5),
            action_end: Some(Frame(7)),
        }
    );
    assert_eq!(
        outcome(&result, "e_late"),
        &CommandOutcome::Rejected {
            frame: Frame(5),
            reason: BlockReason::AtMissed {
                scheduled: Frame(3),
                now: Frame(5),
            },
        }
    );
}

#[test]
fn unreachable_head_leaves_later_commands_not_reached() {
    let u = action(ActionCode::U, 0, 0, 10, vec![segment(1, Vec::new())]);
    let c = action(ActionCode::C, 0, 0, 0, vec![segment(1, Vec::new())]);
    let program = test_program(
        vec![test_operator("alpha", vec![u, c])],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let commands = vec![
        cmd(
            "u_never",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::U,
            },
            CommandTrigger::WhenReady,
        ),
        cmd(
            "c_behind",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::C,
            },
            CommandTrigger::WhenReady,
        ),
    ];
    let result = run_sim(
        &program,
        make_slots(Some(0), None),
        SlotId(0),
        commands,
        5,
        0,
        RandomMode::Expected,
    );

    assert_eq!(
        outcome(&result, "u_never"),
        &CommandOutcome::NeverReady {
            last_reason: Some(BlockReason::InsufficientEnergy {
                need: 10.0,
                have: 0.0,
            }),
        }
    );
    assert_eq!(
        outcome(&result, "c_behind"),
        &CommandOutcome::NotReached {
            reason: NotReachedReason::BlockedByQueue {
                blocker: CommandId(0),
            },
        }
    );
}

#[test]
fn runaway_reaction_chain_is_an_error_not_a_hang() {
    let statuses = vec![status("loop", &["loop"], 1, StackPolicy::Refresh, 10)];
    let reactions = vec![ReactionDef {
        id: "loop".to_string(),
        trigger_tag: "loop".to_string(),
        threshold: 1,
        consume: 1,
        result_status: StatusId(0),
        result_stacks: 1,
    }];
    let mut c_hit = hit(0, 0.0);
    c_hit.statuses.push(StatusApplyDef {
        status: StatusId(0),
        stacks: 1,
        target: EffectTarget::Enemy,
    });
    let c = action(ActionCode::C, 0, 0, 0, vec![segment(1, vec![c_hit])]);
    let program = test_program(
        vec![test_operator("alpha", vec![c])],
        statuses,
        reactions,
        Vec::new(),
    );
    let commands = vec![cmd(
        "c",
        SimCommandKind::Action {
            slot: SlotId(0),
            action: ActionCode::C,
        },
        CommandTrigger::At(Frame(0)),
    )];
    let input = SimInput {
        program: &program,
        slots: make_slots(Some(0), None),
        main: SlotId(0),
        enemy: EnemyId(0),
        enemy_label: "E1".to_string(),
        initial_sp: 0,
        commands,
        end_frame: Frame(2),
        random: RandomMode::Expected,
    };
    let error = run(&input).expect_err("a self-sustaining reaction chain must fail explicitly");
    assert!(error.message.contains("reaction step limit exceeded"));
}

#[test]
fn effective_cooldown_applies_gear_deltas_and_clamps_to_zero() {
    let c = action(ActionCode::C, 60, 0, 0, vec![segment(1, Vec::new())]);
    let gear = vec![
        GearDef {
            trigger: None,
            id: "g1".to_string(),
            name: "Gear 1".to_string(),
            cooldown_deltas: vec![CooldownDeltaDef {
                action: ActionCode::C,
                delta_frames: -15,
            }],
            attack_flat: 0.0,
            attack_percent: 0.0,
        },
        GearDef {
            trigger: None,
            id: "g2".to_string(),
            name: "Gear 2".to_string(),
            cooldown_deltas: vec![CooldownDeltaDef {
                action: ActionCode::C,
                delta_frames: -50,
            }],
            attack_flat: 0.0,
            attack_percent: 0.0,
        },
    ];
    let program = test_program(
        vec![test_operator("alpha", vec![c])],
        Vec::new(),
        Vec::new(),
        gear,
    );

    assert_eq!(
        program.effective_cooldown(OperatorId(0), &[], ActionCode::C),
        Some(EffectiveCooldown {
            base_frames: 60,
            delta_frames: 0,
            effective_frames: 60,
        })
    );
    assert_eq!(
        program.effective_cooldown(OperatorId(0), &[GearId(0), GearId(1)], ActionCode::C,),
        Some(EffectiveCooldown {
            base_frames: 60,
            delta_frames: -65,
            effective_frames: 0,
        })
    );
    assert_eq!(
        program.effective_cooldown(OperatorId(0), &[], ActionCode::H),
        None
    );
}

#[test]
fn team_sp_regen_caps_and_pack_max_rejects_bad_initial_sp() {
    let mut m_hit = hit(2, 1.0);
    m_hit.sp_gain = 15;
    let m = action(ActionCode::M, 0, 0, 0, vec![segment(4, vec![m_hit])]);
    let mut program = test_program(
        vec![test_operator("alpha", vec![m])],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    program.team_sp_max = Some(20);
    program.team_sp_regen = Some(SpRegen {
        amount: 4,
        every_frames: 5,
    });
    let commands = vec![cmd(
        "m",
        SimCommandKind::Action {
            slot: SlotId(0),
            action: ActionCode::M,
        },
        CommandTrigger::At(Frame(0)),
    )];

    let result = run_sim(
        &program,
        make_slots(Some(0), None),
        SlotId(0),
        commands.clone(),
        12,
        0,
        RandomMode::Expected,
    );
    assert_eq!(
        outcome(&result, "m"),
        &CommandOutcome::Accepted {
            frame: Frame(0),
            action_end: Some(Frame(4)),
        }
    );

    let sp_changes: Vec<(Frame, f64, f64, ResourceReason)> = result
        .events
        .iter()
        .filter_map(|event| match &event.kind {
            EventKind::ResourceChanged {
                scope: ResourceScope::TeamSp,
                before,
                after,
                reason,
                ..
            } => Some((event.frame, *before, *after, *reason)),
            _ => None,
        })
        .collect();
    assert_eq!(
        sp_changes,
        vec![
            (Frame(2), 0.0, 15.0, ResourceReason::HitGain(ActionCode::M)),
            (Frame(5), 15.0, 19.0, ResourceReason::SpRegen),
            (Frame(10), 19.0, 20.0, ResourceReason::SpRegen),
        ]
    );
    assert_eq!(result.snapshots.last().expect("snapshot").sp, 20);

    let bad_input = SimInput {
        program: &program,
        slots: make_slots(Some(0), None),
        main: SlotId(0),
        enemy: EnemyId(0),
        enemy_label: "E1".to_string(),
        initial_sp: 21,
        commands,
        end_frame: Frame(12),
        random: RandomMode::Expected,
    };
    let error = run(&bad_input).expect_err("initial sp above the pack cap must fail");
    assert!(error.message.contains("exceeds pack team_sp_max"));
}

#[test]
fn combo_window_requires_main_final_strike_and_is_consumed() {
    let mut final_hit = hit(2, 1.0);
    final_hit.final_strike = true;
    let m = action(ActionCode::M, 0, 0, 0, vec![segment(4, vec![final_hit])]);
    let mut e = action(ActionCode::E, 0, 0, 0, vec![segment(1, Vec::new())]);
    e.requirement = Some(ActionRequirement::MainFinalStrike { window_frames: 3 });
    let program = test_program(
        vec![test_operator("alpha", vec![m, e])],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let commands = vec![
        cmd(
            "e_bad",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::E,
            },
            CommandTrigger::At(Frame(0)),
        ),
        cmd(
            "m",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::M,
            },
            CommandTrigger::At(Frame(0)),
        ),
        cmd(
            "e_ok",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::E,
            },
            CommandTrigger::At(Frame(4)),
        ),
        cmd(
            "e_late",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::E,
            },
            CommandTrigger::At(Frame(6)),
        ),
    ];
    let result = run_sim(
        &program,
        make_slots(Some(0), None),
        SlotId(0),
        commands,
        8,
        0,
        RandomMode::Expected,
    );

    assert_eq!(
        outcome(&result, "e_bad"),
        &CommandOutcome::Rejected {
            frame: Frame(0),
            reason: BlockReason::ComboNotReady {
                action: ActionCode::E,
            },
        }
    );
    assert_eq!(
        outcome(&result, "m"),
        &CommandOutcome::Accepted {
            frame: Frame(0),
            action_end: Some(Frame(4)),
        }
    );
    assert_eq!(
        outcome(&result, "e_ok"),
        &CommandOutcome::Accepted {
            frame: Frame(4),
            action_end: Some(Frame(5)),
        }
    );
    assert_eq!(
        outcome(&result, "e_late"),
        &CommandOutcome::Rejected {
            frame: Frame(6),
            reason: BlockReason::ComboNotReady {
                action: ActionCode::E,
            },
        }
    );

    let window = result.events.iter().find_map(|event| {
        if let EventKind::ComboWindowOpened {
            slot,
            action,
            until,
            source_command,
        } = &event.kind
        {
            Some((event.frame, *slot, *action, *until, *source_command))
        } else {
            None
        }
    });
    assert_eq!(
        window,
        Some((Frame(2), SlotId(0), ActionCode::E, Frame(5), CommandId(1),))
    );
}

#[test]
fn hit_energy_goes_to_self_then_team_and_caps_at_operator_max() {
    let mut c_hit = hit(1, 0.0);
    c_hit.energy_gain = 10.0;
    c_hit.team_energy_gain = 6.5;
    let mut alpha = test_operator(
        "alpha",
        vec![action(
            ActionCode::C,
            0,
            0,
            0,
            vec![segment(2, vec![c_hit])],
        )],
    );
    alpha.energy_max = Some(80.0);
    let mut beta = test_operator(
        "beta",
        vec![action(ActionCode::C, 0, 0, 0, vec![segment(2, Vec::new())])],
    );
    beta.energy_max = Some(80.0);
    let program = test_program(vec![alpha, beta], Vec::new(), Vec::new(), Vec::new());
    let mut slots = make_slots(Some(0), Some(1));
    slots[0].initial_energy = 65;
    slots[1].initial_energy = 75;
    let commands = vec![cmd(
        "c",
        SimCommandKind::Action {
            slot: SlotId(0),
            action: ActionCode::C,
        },
        CommandTrigger::At(Frame(0)),
    )];
    let result = run_sim(
        &program,
        slots,
        SlotId(0),
        commands,
        3,
        0,
        RandomMode::Expected,
    );

    let energy_changes: Vec<(SlotId, f64, f64)> = result
        .events
        .iter()
        .filter_map(|event| match &event.kind {
            EventKind::ResourceChanged {
                scope: ResourceScope::ActorEnergy(slot),
                before,
                after,
                reason: ResourceReason::HitGain(action),
                ..
            } if *action == ActionCode::C => Some((*slot, *before, *after)),
            _ => None,
        })
        .collect();
    assert_eq!(
        energy_changes,
        vec![
            (SlotId(0), 65.0, 75.0),
            (SlotId(0), 75.0, 80.0),
            (SlotId(1), 75.0, 80.0),
        ]
    );
    let last = result.snapshots.last().expect("snapshot");
    assert_eq!(last.actors[0].energy, 80.0);
    assert_eq!(last.actors[1].energy, 80.0);
}

#[test]
fn ally_combo_hit_opens_a_window_for_another_operators_action() {
    let mut alpha_e = action(ActionCode::E, 0, 0, 0, vec![segment(2, Vec::new())]);
    alpha_e.requirement = Some(ActionRequirement::AllyComboHit { window_frames: 3 });
    let alpha = test_operator("alpha", vec![alpha_e]);
    let beta_e = action(ActionCode::E, 0, 0, 0, vec![segment(3, vec![hit(2, 0.5)])]);
    let beta = test_operator("beta", vec![beta_e]);
    let program = test_program(vec![alpha, beta], Vec::new(), Vec::new(), Vec::new());
    let commands = vec![
        cmd(
            "a_e",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::E,
            },
            CommandTrigger::WhenReady,
        ),
        cmd(
            "b_e",
            SimCommandKind::Action {
                slot: SlotId(1),
                action: ActionCode::E,
            },
            CommandTrigger::At(Frame(0)),
        ),
    ];
    let result = run_sim(
        &program,
        make_slots(Some(0), Some(1)),
        SlotId(0),
        commands,
        6,
        0,
        RandomMode::Expected,
    );
    assert_eq!(
        outcome(&result, "b_e"),
        &CommandOutcome::Accepted {
            frame: Frame(0),
            action_end: Some(Frame(3)),
        }
    );
    assert_eq!(
        outcome(&result, "a_e"),
        &CommandOutcome::Accepted {
            frame: Frame(3),
            action_end: Some(Frame(5)),
        }
    );
    let window = result.events.iter().find_map(|event| {
        if let EventKind::ComboWindowOpened {
            slot,
            action,
            until,
            source_command,
        } = &event.kind
        {
            Some((event.frame, *slot, *action, *until, *source_command))
        } else {
            None
        }
    });
    assert_eq!(
        window,
        Some((Frame(2), SlotId(0), ActionCode::E, Frame(5), CommandId(1)))
    );
}

#[test]
fn gear_attack_modifiers_feed_the_damage_calculation() {
    let m = action(ActionCode::M, 0, 0, 0, vec![segment(2, vec![hit(1, 1.0)])]);
    let program = test_program(
        vec![test_operator("alpha", vec![m])],
        Vec::new(),
        Vec::new(),
        vec![GearDef {
            trigger: None,
            id: "g_attack".to_string(),
            name: "Gear Attack".to_string(),
            cooldown_deltas: Vec::new(),
            attack_flat: 10.0,
            attack_percent: 0.1,
        }],
    );
    assert_eq!(program.effective_attack(OperatorId(0), &[]), Some(100.0));
    let effective = program
        .effective_attack(OperatorId(0), &[GearId(0)])
        .expect("operator has attack");
    assert!((effective - 121.0).abs() < 1e-9);

    let mut slots = make_slots(Some(0), None);
    slots[0].gears = vec![GearId(0)];
    let commands = vec![cmd(
        "m",
        SimCommandKind::Action {
            slot: SlotId(0),
            action: ActionCode::M,
        },
        CommandTrigger::At(Frame(0)),
    )];
    let result = run_sim(
        &program,
        slots,
        SlotId(0),
        commands,
        3,
        0,
        RandomMode::Expected,
    );
    let damage = result
        .events
        .iter()
        .find_map(|event| match &event.kind {
            EventKind::Hit { damage, .. } => Some(*damage),
            _ => None,
        })
        .expect("hit event");
    assert!((damage - 121.0).abs() < 1e-9);
}

#[test]
fn snapshot_selection_preserves_events_and_outcomes() {
    let action = action(ActionCode::C, 10, 1, 0, vec![segment(4, Vec::new())]);
    let program = test_program(
        vec![test_operator("alpha", vec![action])],
        vec![],
        vec![],
        vec![],
    );
    let input = SimInput {
        program: &program,
        slots: make_slots(Some(0), None),
        main: SlotId(0),
        enemy: EnemyId(0),
        enemy_label: "E1".into(),
        initial_sp: 2,
        commands: vec![cmd(
            "cast",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::C,
            },
            CommandTrigger::At(Frame(0)),
        )],
        end_frame: Frame(15),
        random: RandomMode::Expected,
    };
    let mut expected = run(&input).unwrap();
    assert_eq!(expected.snapshots.len(), 15);
    let keep = |f: Frame| (2..5).contains(&f.0);
    expected.snapshots.retain(|s| keep(s.frame));
    assert_eq!(run_with_snapshots(&input, keep).unwrap(), expected);
    expected.snapshots.clear();
    assert_eq!(run_with_snapshots(&input, |_| false).unwrap(), expected);
}

#[test]
fn enemy_threshold_opens_only_on_crossing_and_rearms_after_consumption() {
    let apply = |at, target, stacks| {
        let mut h = hit(at, 0.0);
        h.statuses.push(StatusApplyDef {
            status: StatusId(0),
            stacks,
            target,
        });
        h
    };
    let hits = vec![
        apply(0, EffectTarget::SelfActor, 4),
        apply(1, EffectTarget::Enemy, 3),
        apply(2, EffectTarget::Enemy, 1),
        apply(3, EffectTarget::Enemy, 1), // capped refresh
        apply(5, EffectTarget::Enemy, 3),
        apply(6, EffectTarget::Enemy, 2), // clamped to four
    ];
    let lift = action(ActionCode::C, 0, 0, 0, vec![segment(7, hits)]);
    let mut clear = hit(1, 0.0);
    clear.consume_enemy = Some(StatusId(0));
    let mut smash = action(ActionCode::E, 0, 0, 0, vec![segment(2, vec![clear])]);
    smash.requirement = Some(ActionRequirement::EnemyStacksReached {
        status: StatusId(0),
        stacks: 4,
        window_frames: 3,
    });
    let program = test_program(
        vec![
            test_operator("alpha", vec![lift]),
            test_operator("beta", vec![smash]),
        ],
        vec![status("breach", &[], 4, StackPolicy::Stack, 10)],
        vec![],
        vec![],
    );
    let commands = vec![
        cmd(
            "lift",
            SimCommandKind::Action {
                slot: SlotId(0),
                action: ActionCode::C,
            },
            CommandTrigger::At(Frame(0)),
        ),
        cmd(
            "smash",
            SimCommandKind::Action {
                slot: SlotId(1),
                action: ActionCode::E,
            },
            CommandTrigger::WhenReady,
        ),
    ];
    let result = run_sim(
        &program,
        make_slots(Some(0), Some(1)),
        SlotId(0),
        commands,
        12,
        0,
        RandomMode::Expected,
    );
    let opened: Vec<_> = result
        .events
        .iter()
        .filter_map(|e| matches!(e.kind, EventKind::ComboWindowOpened { .. }).then_some(e.frame))
        .collect();
    assert_eq!(opened, [Frame(2), Frame(6)]);
    assert!(result.events.iter().any(|e| e.frame == Frame(4)
        && matches!(
            e.kind,
            EventKind::StatusChanged {
                target: StatusTarget::Enemy,
                kind: StatusChangeKind::Consumed,
                stacks_before: 4,
                stacks_after: 0,
                ..
            }
        )));
}
