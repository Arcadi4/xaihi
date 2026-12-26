//! Compact, conditional hints. Keep the original trigger alongside the providers.
use std::collections::BTreeSet;
use xaihi_pack::relations::{Alternative, Provider, Team};

#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum Format {
    Text,
    Json,
}

fn sources(items: &[&Provider], show_state: bool) -> String {
    let mut seen = BTreeSet::new();
    let mut names = Vec::new();
    for p in items {
        let s = &p.source;
        let e = &p.effect;
        let skill = match s.kind {
            1 => "战技",
            2 => "终结",
            3 => "连携",
            _ => "其他",
        };
        let mut text = format!("{}{skill}", s.name);
        if show_state || e.seconds.is_some() {
            text.push_str(&format!("·{}", e.state));
        }
        if let Some(sec) = &e.seconds {
            text.push_str(&format!("{sec}s"));
        }
        if e.delayed {
            text.push_str("(延迟)");
        }
        if e.random {
            text.push_str("(随机)");
        } else if !s.mode.is_empty() || e.conditional {
            text.push_str("(有条件)");
        }
        if seen.insert(text.clone()) {
            names.push(text);
        }
    }
    names.join("、")
}

fn describe(link: &Alternative) -> String {
    let e = &link.condition;
    let mut label = match e.event.as_str() {
        "heavy" => "主控重击",
        "execute" => "主控处决",
        "attacked" => "主控受击",
        "enter" => "新进入",
        "apply" => "施加",
        "consume" => "消耗",
        "absorb" => "吸收",
        "joint" => "同一目标同时有",
        "otherComboDamage" => "他人连携造成伤害",
        "burst" => "法术爆发伤害",
        "stagger" => "失衡",
        "breakpoint" => "失衡节点",
        "depleted" => "回复次数耗尽",
        "full" => "需核对",
        _ => "条件待核对",
    }
    .to_owned();
    if !e.stacks.is_empty() {
        label.push_str(&format!("{}层", e.stacks));
    }
    label.push_str(&e.state.join(if e.event == "joint" { "和" } else { "或" }));
    if e.event == "depleted" {
        label = format!("{}回复次数耗尽", e.needs.join("或"));
    } else if !e.needs.is_empty() {
        label.push_str(&format!("时同一目标已有{}", e.needs.join("或")));
    }
    if !e.absent.is_empty() {
        label.push_str(&format!("时目标均无{}", e.absent.join("、")));
    }
    if !e.gate.is_empty() {
        label.push_str(&format!("（{}）", e.gate));
    }
    if !link.triggers.is_empty() {
        label.push_str(&format!(" ← {}", sources(&link.triggers, false)));
    }
    if !link.prerequisites.is_empty() {
        label.push_str(&format!(
            "；状态来源 {}",
            sources(&link.prerequisites, true)
        ));
    }
    if !link.missing.is_empty() {
        label.push_str(&format!("（未识别{}）", link.missing.join("、")));
    }
    label
}

pub(super) fn append(team: &Team, lines: &mut Vec<String>, explicit: bool) {
    let combos = team.combos();
    if combos.is_empty() && !explicit {
        return;
    }
    lines.push(
        "连携候选 · 仍需手动发动、检查同一目标、冷却与命中。状态持续时间不等于按键窗口。".into(),
    );
    let mut seen = BTreeSet::new();
    for combo in combos {
        let mut text = combo.source.name.to_owned();
        if !combo.source.mode.is_empty() {
            text.push_str(&format!("({})", combo.source.mode));
        }
        let paths = combo.alternatives.iter().map(describe).collect::<Vec<_>>();
        if paths.is_empty() {
            text.push_str(&format!(" · 条件待核对 {}", combo.trigger));
        } else {
            text.push_str(&format!(" · {}", paths.join(" / ")));
        }
        if seen.insert(text.clone()) {
            lines.push(text);
        }
    }
    if !team.incomplete.is_empty() {
        lines.push(format!(
            "缺少关联数据 {}，需重建图鉴。",
            team.incomplete.join("、")
        ));
    }
}
