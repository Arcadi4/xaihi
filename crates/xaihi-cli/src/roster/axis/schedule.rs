//! Resolve source references and expand data-backed attacks. Battle events remain symbolic.
use super::{
    Diagnostic, FPS, Groups, Program, error, sheet,
    syntax::{Action, Time, words},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Deserialize)]
struct Segment {
    id: String,
    offset: u32,
    #[serde(rename = "nextWindow")]
    window: Option<[u32; 2]>,
}

#[derive(Deserialize)]
struct Sequence {
    steps: Vec<Segment>,
}

#[derive(Deserialize)]
struct Skill {
    #[serde(rename = "basicSequence")]
    sequence: Option<Sequence>,
}

fn chain(
    cards: &[&super::super::Card],
    count: usize,
    n: usize,
) -> Result<Vec<Vec<Segment>>, Diagnostic> {
    let mut profiles: Vec<Vec<Segment>> = Vec::new();
    for card in cards {
        let skills: Vec<Skill> =
            serde_json::from_str(&card.skills).map_err(|e| error(n, "E_CHAIN", e.to_string()))?;
        let mut list = skills
            .into_iter()
            .find_map(|s| s.sequence)
            .map(|s| s.steps)
            .unwrap_or_default();
        if list.len() < count {
            return Err(error(
                n,
                "E_CHAIN",
                format!(
                    "{} 仅有 {} 段可确认的普攻，缺第 {} 段衔接数据。重建图鉴或逐段标帧",
                    card.name,
                    list.len(),
                    list.len() + 1
                ),
            ));
        }
        list.truncate(count);
        // A shared display name can have distinct source IDs. Only defer the
        // profile choice when every requested segment agrees across profiles.
        let same_route = |first: &[Segment]| {
            first.iter().zip(&list).all(|(a, b)| {
                a.offset == b.offset
                    && a.window == b.window
                    && (a.id == b.id
                        || a.id.strip_prefix(&cards[0].id).is_some_and(|suffix| {
                            suffix.starts_with('_') && b.id.strip_prefix(&card.id) == Some(suffix)
                        }))
            })
        };
        if list[0].offset != 0
            || list.windows(2).any(|pair| pair[0].offset >= pair[1].offset)
            || profiles.first().is_some_and(|v| !same_route(v))
        {
            return Err(error(n, "E_CHAIN", "同名分支或普攻间隔不明确，请逐段指定"));
        }
        profiles.push(list);
    }
    if profiles.is_empty() {
        return Err(error(n, "E_CHAIN", "缺少普攻数据"));
    }
    Ok(profiles)
}

pub(super) fn frame(s: &sheet::Step) -> Option<u32> {
    s.at_seconds.map(|t| (t * f64::from(FPS)).round() as u32)
}

// Retain explicit time dependencies after interleaving tracks. A backend may
// discover that an automatically expanded segment needs a later input frame.
pub(super) fn bases(p: &Program, steps: &[sheet::Step]) -> Vec<Option<usize>> {
    let mut lines = HashMap::<usize, Vec<usize>>::new();
    for (index, step) in steps.iter().enumerate() {
        lines
            .entry(step.source_line.unwrap())
            .or_default()
            .push(index);
    }
    let mut bases = vec![None; steps.len()];
    let mut labels = HashMap::new();
    let mut last = None;
    for a in &p.actions {
        let indices = &lines[&a.body];
        let mut parent = match a.time {
            Time::Relative(_) => last,
            Time::Anchor(name, _) => labels.get(name).copied(),
            _ => None,
        };
        for &i in indices {
            bases[i] = parent;
            parent = Some(i);
        }
        last = parent;
        if let Some(label) = a.label {
            labels.insert(label, indices[0]);
        }
    }
    bases
}

fn instruction<'a>(
    a: &Action<'a>,
    members: &[sheet::Member],
    groups: &Groups,
) -> Result<(sheet::Step<'a>, Option<usize>), Diagnostic> {
    let n = a.body;
    let (key, mut note) = words(a.spec);
    if key.contains('@') {
        return Err(error(n, "E_TIME", "在行首写时间或 ?，不要重复使用 @"));
    }
    let (action, id) = key
        .split_once(':')
        .map(|(a, k)| (a, Some(k)))
        .unwrap_or((key, None));
    let mut step =
        sheet::step(action, members, groups).map_err(|e| error(n, "E_ACTION", e.message))?;
    let (first, rest) = words(note);
    let mut count = None;
    let repeat = |s: &str| {
        s.strip_prefix('x').is_some_and(|tail| {
            tail.is_empty()
                || tail.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-'))
        })
    };
    if repeat(first) {
        let valid = step.action == "普攻"
            && id.is_none()
            && !matches!(a.time, Time::Optional | Time::Ready(..) | Time::Hit(..));
        count = Some(
            first[1..]
                .parse::<usize>()
                .ok()
                .filter(|k| valid && *k > 0)
                .ok_or_else(|| {
                    error(
                        n,
                        "E_CHAIN",
                        "xN 只适用于有固定时间且未指定分支的普攻，N 为正整数",
                    )
                })?,
        );
        note = rest;
    }
    let token = words(note).0;
    if repeat(token)
        || matches!(
            token.split(['(', ':']).next(),
            Some("if" | "when" | "after" | "else" | "repeat")
        )
    {
        return Err(error(
            n,
            "E_SYNTAX",
            "动作后的文字不会执行。事件放在独立的 when 或 after 行，注释用 #",
        ));
    }
    if let Some(id) = id {
        let suffix = format!("_{id}");
        let mut matches = step
            .source_skill_ids
            .iter()
            .filter(|x| x.ends_with(&suffix));
        let exact = step.source_skill_ids.iter().find(|x| x.as_str() == id);
        let selected = exact.or_else(|| matches.next().filter(|_| matches.next().is_none()));
        step.skill_id = Some(
            selected
                .filter(|_| !id.is_empty())
                .ok_or_else(|| {
                    error(
                        n,
                        "E_BRANCH",
                        format!(
                            "无法唯一匹配 {action}:{id}，可选 {}",
                            step.source_skill_ids.join(", ")
                        ),
                    )
                })?
                .clone(),
        );
    }
    step.instruction = note;
    step.source_line = Some(n);
    step.situational = matches!(a.time, Time::Optional);
    Ok((step, count))
}

fn wait(
    a: &Action,
    step: &sheet::Step,
    steps: &[sheet::Step],
    members: &[sheet::Member],
    labels: &HashMap<&str, usize>,
) -> Result<Value, Diagnostic> {
    let n = a.line;
    let name = members[step.slot - 1].name;
    if steps.is_empty() {
        return Err(error(n, "E_EVENT", "等待事件前需要至少一个固定输入"));
    }
    match a.time {
        Time::Ready(reference, delay) => {
            if step.action != "连携" || reference.split_once('/') != Some((name, "连携")) {
                return Err(error(
                    n,
                    "E_EVENT",
                    "when 仅支持等待本次连携所属干员的连携窗口",
                ));
            }
            Ok(json!({"event":"ready","delay":delay.0,"maxDelay":delay.1,"line":n}))
        }
        Time::Hit(reference, delay) => {
            let from = if let Some((actor, action)) = reference.split_once('/') {
                let mut matches = steps.iter().filter(|s| {
                    !s.situational && s.action == action && members[s.slot - 1].name == actor
                });
                let first = matches.next().and_then(|s| s.source_line);
                if matches.next().is_some() {
                    return Err(error(
                        n,
                        "E_EVENT",
                        "有多个同名动作，请给来源命名并用 after 锚点.hit",
                    ));
                }
                first
            } else {
                labels.get(reference).copied()
            };
            let from =
                from.ok_or_else(|| error(n, "E_EVENT", format!("未找到此前的动作 {reference}")))?;
            Ok(json!({"event":"hit","delay":delay.0,"maxDelay":delay.1,"line":n,"fromLine":from}))
        }
        _ => unreachable!(),
    }
}

pub(super) fn expand<'a>(
    p: &Program<'a>,
    members: &[sheet::Member],
    groups: &Groups,
    warnings: &mut Vec<Value>,
) -> Result<Vec<sheet::Step<'a>>, Diagnostic> {
    let mut steps: Vec<sheet::Step> = Vec::new();
    let mut labels = HashMap::new();
    let mut occupied = HashMap::new();
    let mut previous_start = None;
    for a in &p.actions {
        let n = a.line;
        let (mut step, count) = instruction(a, members, groups)?;
        let add = |base: u32, delta: u32| {
            base.checked_add(delta)
                .ok_or_else(|| error(n, "E_TIME", "帧数溢出"))
        };
        let time = match a.time {
            Time::At(t) => Some(t),
            Time::Relative(delta) => {
                let last = steps
                    .last()
                    .ok_or_else(|| error(n, "E_TIME", "第一步必须使用绝对时间"))?;
                let base = frame(last)
                    .ok_or_else(|| error(n, "E_TIME", "事件时点待求解，请改用锚点或绝对时间"))?;
                if step.slot != last.slot {
                    warnings.push(
                        json!({"line":n,"code":"W_RELATIVE","relativeTo":last.source_line,
                        "message":"偏移跟随上一行的其他干员。固定参照可用 锚点+帧数。"}),
                    );
                }
                Some(add(base, delta)?)
            }
            Time::Anchor(label, delta) => {
                let base = labels
                    .get(label)
                    .and_then(|line| steps.iter().find(|s| s.source_line == Some(*line)))
                    .and_then(frame)
                    .ok_or_else(|| {
                        error(n, "E_ANCHOR", format!("未找到此前有固定时间的锚点 {label}"))
                    })?;
                Some(add(base, delta)?)
            }
            Time::Ready(..) | Time::Hit(..) => {
                step.wait = Some(wait(a, &step, &steps, members, &labels)?);
                None
            }
            Time::Optional => None,
        };
        if let Some(label) = a.label
            && labels.insert(label, a.body).is_some()
        {
            return Err(error(n, "E_ANCHOR", format!("重复锚点 {label}")));
        }
        if let Some(t) = time {
            if previous_start.is_some_and(|prior| prior > t) {
                return Err(error(n, "E_ORDER", "固定动作时间倒序"));
            }
            previous_start = Some(t);
        }
        let segments = count
            .map(|k| chain(&groups[members[step.slot - 1].name], k, n))
            .transpose()?;
        for idx in 0..count.unwrap_or(1) {
            let mut item = step.clone();
            let mut offset = 0;
            if let Some(parts) = &segments {
                let ids: std::collections::BTreeSet<_> =
                    parts.iter().map(|p| p[idx].id.clone()).collect();
                if !ids.iter().all(|id| item.source_skill_ids.contains(id)) {
                    return Err(error(n, "E_CHAIN", "段 ID 不属于普攻"));
                }
                item.source_skill_ids = ids.into_iter().collect();
                item.skill_id =
                    (item.source_skill_ids.len() == 1).then(|| item.source_skill_ids[0].clone());
                item.segment = Some(idx + 1);
                offset = parts[0][idx].offset;
            }
            if let Some(t) = time {
                let t = add(t, offset)?;
                if t >= p.period {
                    return Err(error(
                        n,
                        "E_PERIOD",
                        format!("{t}f 超出单轮 [0, {})", p.period),
                    ));
                }
                if let Some(other) = occupied.insert((item.slot, t), n) {
                    return Err(error(
                        n,
                        "E_COLLISION",
                        format!("与第 {other} 行同一干员同帧，请调整 {t}f"),
                    ));
                }
                item.at_seconds = Some(f64::from(t) / f64::from(FPS));
            }
            steps.push(item);
        }
    }
    // Other tracks may interleave the segments of a burst, but a wait is a barrier.
    for fixed in steps.split_mut(|s| s.wait.is_some() || s.situational) {
        fixed.sort_by_key(|s| frame(s));
    }
    Ok(steps)
}
