//! Parse a bounded, non-executable source language. No catalog access.
use super::FPS;
use clap::Parser;

pub(super) struct Diagnostic {
    pub(super) line: usize,
    pub(super) code: &'static str,
    pub(super) message: String,
}

pub(super) fn error(line: usize, code: &'static str, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        line,
        code,
        message: message.into(),
    }
}

pub(super) fn words(s: &str) -> (&str, &str) {
    s.split_once(char::is_whitespace)
        .map(|(key, rest)| (key, rest.trim()))
        .unwrap_or((s, ""))
}

// Exact integer arithmetic. Seconds round once to the nearest frame, halves up.
fn frames(time: &str) -> Option<u32> {
    let number = |s: &str| {
        if s.bytes().all(|b| b.is_ascii_digit()) {
            s.parse::<u32>().ok()
        } else {
            None
        }
    };
    if let Some(n) = time.strip_suffix('f') {
        return number(n);
    }
    let n = time.strip_suffix('s')?;
    let (seconds, fraction) = match n.split_once('.') {
        None => (n, 0),
        Some((whole, f)) if f.len() <= 3 => (whole, number(f)? * 10_u32.pow(3 - f.len() as u32)),
        _ => return None,
    };
    number(seconds)?
        .checked_mul(FPS)?
        .checked_add((fraction * FPS + 500) / 1000)
}

#[derive(Clone, Copy)]
pub(super) enum Time<'a> {
    At(u32),
    Relative(u32),
    Anchor(&'a str, u32),
    Ready(&'a str, (u32, u32)),
    Hit(&'a str, (u32, u32)),
    Optional,
}

pub(super) struct Action<'a> {
    pub line: usize,
    pub body: usize,
    pub label: Option<&'a str>,
    pub time: Time<'a>,
    pub spec: &'a str,
}

pub(super) struct Gear<'a> {
    pub line: usize,
    pub spec: &'a str,
    pub auto: bool,
    pub pieces: Vec<(usize, &'a str)>,
}

#[derive(Default)]
pub(super) struct Program<'a> {
    pub team: Vec<String>,
    pub team_line: usize,
    pub combo_priority: Vec<String>,
    pub expect: Vec<String>,
    pub expect_line: Option<usize>,
    pub expect_lines: std::collections::BTreeMap<String, usize>,
    pub period: u32,
    pub gear: Vec<Gear<'a>>,
    pub optimize: Option<&'a str>,
    pub actions: Vec<Action<'a>>,
    pub tip: Option<&'a str>,
}

#[derive(Clone, Copy)]
struct Line<'a> {
    n: usize,
    indent: usize,
    text: &'a str,
}

fn children<'a, 'b>(parent: Line, rest: &mut &'b [Line<'a>]) -> Result<&'b [Line<'a>], Diagnostic> {
    let count = rest.iter().take_while(|l| l.indent > parent.indent).count();
    if count == 0 {
        return Err(error(parent.n, "E_BLOCK", "需要缩进的内容"));
    }
    let (block, tail) = rest.split_at(count);
    *rest = tail;
    Ok(block)
}

fn expectation(line: Line) -> Result<String, Diagnostic> {
    let parts: Vec<_> = line.text.split_whitespace().collect();
    let key = match parts.as_slice() {
        ["combos", ">=", n] => format!("min-combos={n}"),
        ["inputs", "<=", n] => format!("max-inputs={n}"),
        ["switches", "<=", n] => format!("max-switches={n}"),
        ["sp_delta", ">=", n] => format!("min-sp-delta={n}"),
        ["no-sp-loss"] => "no-sp-loss".to_owned(),
        ["require-target-check"] => "require-target-check".to_owned(),
        _ => {
            return Err(error(
                line.n,
                "E_EXPECT",
                "支持 combos >= N、inputs <= N、switches <= N、sp_delta >= N、no-sp-loss 或 require-target-check",
            ));
        }
    };
    Ok(format!("--{key}"))
}

fn label_ok(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|ch| ch == '_' || ch.is_alphanumeric())
}

fn offset(s: &str, n: usize) -> Result<u32, Diagnostic> {
    s.strip_prefix('+')
        .and_then(frames)
        .ok_or_else(|| error(n, "E_TIME", "偏移应写作 +12f 或 +0.5s"))
}

fn action<'a>(row: Line<'a>, rest: &mut &[Line<'a>]) -> Result<Action<'a>, Diagnostic> {
    let n = row.n;
    let (key, value) = words(row.text);
    let label = key.strip_suffix(':');
    if label.is_some_and(|s| !label_ok(s)) {
        return Err(error(n, "E_ANCHOR", "锚点名称只能使用文字、数字和下划线"));
    }
    let (key, value) = if label.is_some() {
        words(value)
    } else {
        (key, value)
    };
    if value.is_empty() {
        return Err(error(n, "E_SYNTAX", "缺少动作"));
    }
    let mut spec = value;
    let mut body = n;
    let time =
        match key {
            "?" => Time::Optional,
            "when" | "after" => {
                let (source, delay) = words(value);
                let delay = if delay.is_empty() {
                    (0, 0)
                } else if let Some((start, end)) = delay.split_once("..") {
                    let start = offset(start, n)?;
                    let end = frames(end.strip_prefix('+').unwrap_or(end))
                        .filter(|end| *end >= start)
                        .ok_or_else(|| error(n, "E_TIME", "偏移范围应递增，例如 +8f..12f"))?;
                    (start, end)
                } else {
                    let t = offset(delay, n)?;
                    (t, t)
                };
                let block = children(row, rest)?;
                if block.len() != 1 {
                    return Err(error(block[1].n, "E_BLOCK", "每个事件只允许一个动作"));
                }
                body = block[0].n;
                spec = block[0].text;
                match (key, source.rsplit_once('.')) {
                    ("when", Some((name, "ready"))) if !name.is_empty() => Time::Ready(name, delay),
                    ("after", Some((name, "hit"))) if !name.is_empty() => Time::Hit(name, delay),
                    _ => {
                        return Err(error(
                            n,
                            "E_EVENT",
                            "使用 when 干员/连携.ready 或 after 干员/动作.hit",
                        ));
                    }
                }
            }
            _ if key.starts_with('+') => Time::Relative(offset(key, n)?),
            _ if key.contains('+') => {
                let (name, delta) = key.split_once('+').unwrap();
                if !label_ok(name) {
                    return Err(error(n, "E_ANCHOR", "无效的锚点名称"));
                }
                Time::Anchor(
                    name,
                    frames(delta).ok_or_else(|| error(n, "E_TIME", "锚点偏移需要时间单位"))?,
                )
            }
            _ => Time::At(frames(key).ok_or_else(|| {
                error(n, "E_TIME", "使用 30f、+0.5s 或 锚点+12f，秒数最多三位小数")
            })?),
        };
    if label.is_some() && matches!(time, Time::Optional) {
        return Err(error(n, "E_ANCHOR", "择机动作不能作为锚点"));
    }
    Ok(Action {
        line: n,
        body,
        label,
        time,
        spec,
    })
}

fn push<'a>(p: &mut Program<'a>, a: Action<'a>) -> Result<(), Diagnostic> {
    if !matches!(a.time, Time::Optional)
        && p.actions
            .last()
            .is_some_and(|x| matches!(x.time, Time::Optional))
    {
        return Err(error(a.line, "E_ORDER", "择机动作应放在所有固定动作后"));
    }
    p.actions.push(a);
    Ok(())
}

pub(super) fn parse(text: &str) -> Result<Program<'_>, Diagnostic> {
    let mut p = Program::default();
    let mut priority_line = None;
    let rows: Vec<_> = text
        .lines()
        .enumerate()
        .filter_map(|(index, raw)| {
            let line = raw.split('#').next()?.trim_end();
            let content = line.trim_start();
            (!content.is_empty()).then_some(Line {
                n: index + 1,
                indent: line.len() - content.len(),
                text: content,
            })
        })
        .collect();
    let mut lines = rows.as_slice();
    let mut rotation = false;
    while let Some((&row, rest)) = lines.split_first() {
        lines = rest;
        let n = row.n;
        if row.indent != rows[0].indent {
            return Err(error(n, "E_BLOCK", "意外缩进"));
        }
        let (key, value) = words(row.text);
        match key {
            "team" => {
                p.team = value.split_whitespace().map(str::to_owned).collect();
                if p.team_line != 0 || p.team.len() != 4 || super::super::names(&p.team).len() != 4
                {
                    return Err(error(
                        n,
                        "E_TEAM",
                        "只写一行 team 和四位不同的干员，用空格分隔，主控在前",
                    ));
                }
                p.team_line = n;
            }
            "combo-priority" => {
                if priority_line.replace(n).is_some() {
                    return Err(error(n, "E_PRIORITY", "重复的 combo-priority"));
                }
                p.combo_priority = value.split_whitespace().map(str::to_owned).collect();
            }
            "period" | "rotation" => {
                if p.period != 0 {
                    return Err(error(n, "E_PERIOD", "只能有一个 period 或 rotation"));
                }
                p.period = frames(value)
                    .filter(|v| (1..=18000).contains(v))
                    .ok_or_else(|| error(n, "E_PERIOD", "周期应为 1 至 18000 帧"))?;
                if key == "rotation" {
                    if !p.actions.is_empty() {
                        return Err(error(n, "E_BLOCK", "rotation 不能混用顶层动作"));
                    }
                    rotation = true;
                    let mut block = children(row, &mut lines)?;
                    let indent = block[0].indent;
                    while let Some((&row, rest)) = block.split_first() {
                        block = rest;
                        if row.indent != indent {
                            return Err(error(row.n, "E_BLOCK", "同级动作的缩进应一致"));
                        }
                        push(&mut p, action(row, &mut block)?)?;
                    }
                }
            }
            "expect" => {
                if p.expect_line.replace(n).is_some() {
                    return Err(error(n, "E_EXPECT", "重复 expect"));
                }
                if value.is_empty() {
                    let block = children(row, &mut lines)?;
                    for &test in block {
                        if test.indent != block[0].indent {
                            return Err(error(test.n, "E_BLOCK", "验收条件缩进不一致"));
                        }
                        let flag = expectation(test)?;
                        let key = flag.split('=').next().unwrap().trim_start_matches('-');
                        p.expect_lines.insert(key.to_owned(), test.n);
                        p.expect.push(flag);
                        validate_expect(&p.expect, test.n)?;
                    }
                } else {
                    p.expect = value.split_whitespace().map(|s| format!("--{s}")).collect();
                    validate_expect(&p.expect, n)?;
                }
            }
            "optimize" => {
                let mut goals = std::collections::BTreeSet::new();
                if value.is_empty()
                    || p.optimize.replace(value).is_some()
                    || !value.split_whitespace().all(|k| {
                        matches!(k, "damage" | "dps" | "period" | "combo_rate" | "skill_rate")
                            && goals.insert(k)
                    })
                {
                    return Err(error(
                        n,
                        "E_OPTIMIZE",
                        "optimize 只写一行，按优先级列出不重复的 damage、dps、period、combo_rate 或 skill_rate",
                    ));
                }
            }
            "gear" if !value.is_empty() => {
                let (name, mode) = words(value);
                let mut auto = mode == "auto";
                let mut pieces = Vec::new();
                let spec = if value.contains('/') {
                    value
                } else if auto {
                    name
                } else {
                    if !mode.is_empty() {
                        return Err(error(n, "E_GEAR", "使用 gear 干员 auto 或缩进装备列表"));
                    }
                    let block = children(row, &mut lines)?;
                    for item in block {
                        if item.indent != block[0].indent {
                            return Err(error(item.n, "E_BLOCK", "同级装备缩进不一致"));
                        }
                        if item.text == "auto" {
                            if auto {
                                return Err(error(item.n, "E_GEAR", "重复 auto"));
                            }
                            auto = true;
                        } else {
                            pieces.push((item.n, item.text));
                        }
                    }
                    name
                };
                p.gear.push(Gear {
                    line: n,
                    spec,
                    auto,
                    pieces,
                });
            }
            "tip" if !value.is_empty() && p.tip.is_none() => p.tip = Some(value),
            "tip" | "gear" => return Err(error(n, "E_SYNTAX", "缺少参数或重复 tip")),
            _ if rotation => return Err(error(n, "E_BLOCK", "动作应放在 rotation 内")),
            _ => push(&mut p, action(row, &mut lines)?)?,
        }
    }
    let end = text.lines().count() + 1;
    if p.team_line == 0 {
        return Err(error(end, "E_TEAM", "缺少 team"));
    }
    if let Some(n) = priority_line
        && (p.combo_priority.len() != p.team.len()
            || super::super::names(&p.combo_priority) != super::super::names(&p.team))
    {
        return Err(error(n, "E_PRIORITY", "按连携优先级列出全队四人，每人一次"));
    }
    if p.period == 0 {
        return Err(error(end, "E_PERIOD", "缺少 period"));
    }
    if p.actions.iter().all(|a| matches!(a.time, Time::Optional)) {
        return Err(error(end, "E_TIME", "至少需要一个固定动作"));
    }
    Ok(p)
}

fn validate_expect(flags: &[String], n: usize) -> Result<(), Diagnostic> {
    let args = std::iter::once("expect").chain(flags.iter().map(String::as_str));
    crate::review::Checks::try_parse_from(args).map_err(|e| error(n, "E_EXPECT", e.to_string()))?;
    if flags.iter().any(|x| x == "--pretty" || x == "--rounds") {
        return Err(error(n, "E_EXPECT", "expect 仅接受验收条件"));
    }
    Ok(())
}
