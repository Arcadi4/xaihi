use super::{Card, Failure, Options};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs::File, io::Write, path::Path};

#[derive(Deserialize)]
struct Skill {
    #[serde(rename = "type")]
    kind: usize,
    name: String,
}

#[derive(Serialize)]
struct Member<'a> {
    slot: usize,
    name: &'a str,
    stars: u8,
    element: &'a str,
    source_ids: Vec<&'a str>,
}

#[derive(Serialize)]
struct Step<'a> {
    slot: usize,
    action: &'a str,
    skill: String,
    instruction: &'a str,
}

#[derive(Serialize)]
struct Sheet<'a> {
    schema: &'static str,
    data_version: &'a str,
    simulated: bool,
    main_slot: usize,
    members: Vec<Member<'a>>,
    steps: Vec<Step<'a>>,
    tip: Option<&'a str>,
}

fn step<'a>(
    text: &'a str,
    team: &[Member],
    groups: &HashMap<&str, Vec<&Card>>,
) -> Result<Step<'a>, Failure> {
    let invalid = || {
        Failure::input(format!(
            "请按「队员名/战技 操作说明」填写步骤，可用普攻、战技、终结、连携。收到 {text}"
        ))
    };
    let (key, instruction) = text
        .trim()
        .split_once(char::is_whitespace)
        .ok_or_else(invalid)?;
    let (name, action) = key.split_once('/').ok_or_else(invalid)?;
    let member = team.iter().find(|m| m.name == name).ok_or_else(invalid)?;
    let kind = ["普攻", "战技", "终结", "连携"]
        .iter()
        .position(|k| *k == action)
        .ok_or_else(invalid)?;
    let mut skill = None;
    for card in &groups[name] {
        let skills: Vec<Skill> =
            serde_json::from_str(&card.skills).map_err(|e| Failure::input(e.to_string()))?;
        let mut matching = skills.into_iter().filter(|s| s.kind == kind);
        let current = matching.next().ok_or_else(invalid)?.name;
        if current.is_empty()
            || matching.next().is_some()
            || skill.as_ref().is_some_and(|s| s != &current)
        {
            return Err(Failure::input(format!("{key} 技能名称缺失或有歧义")));
        }
        skill = Some(current);
    }
    Ok(Step {
        slot: member.slot,
        action,
        skill: skill.ok_or_else(invalid)?,
        instruction: instruction.trim(),
    })
}

pub(super) fn write(
    path: &Path,
    options: &Options,
    groups: &HashMap<&str, Vec<&Card>>,
    version: &str,
) -> Result<(), Failure> {
    if groups.len() != 4 || options.include.len() != 4 || options.step.is_empty() {
        return Err(Failure::input(
            "用 --include 指定四位不同的可用干员（主控在前），用 --step 写出操作",
        ));
    }
    let mut members = Vec::new();
    for (index, name) in options.include.iter().enumerate() {
        let cards = groups
            .get(name.trim())
            .ok_or_else(|| Failure::input("导出请使用干员名称"))?;
        let first = cards[0];
        if cards
            .iter()
            .any(|c| c.stars != first.stars || c.element != first.element)
        {
            return Err(Failure::input(format!("{name} 同名记录属性不一致")));
        }
        members.push(Member {
            slot: index + 1,
            name: &first.name,
            stars: first.stars,
            element: &first.element,
            source_ids: cards.iter().map(|c| c.id.as_str()).collect(),
        });
    }
    let steps = options
        .step
        .iter()
        .map(|s| step(s, &members, groups))
        .collect::<Result<_, _>>()?;
    let sheet = Sheet {
        schema: "xaihi.team.v1",
        data_version: version,
        simulated: false,
        main_slot: 1,
        members,
        steps,
        tip: options.tip.as_deref(),
    };
    let data = match path.extension().and_then(|ext| ext.to_str()) {
        Some("json") => {
            serde_json::to_string_pretty(&sheet).map_err(|e| Failure::input(e.to_string()))?
        }
        Some("html") => render(&sheet),
        _ => return Err(Failure::input("导出文件名应以 .html 或 .json 结尾")),
    };
    File::create_new(path)
        .and_then(|mut f| f.write_all(data.as_bytes()))
        .map_err(|e| Failure::input(format!("{}: {e}", path.display())))?;
    println!("已导出 {}", path.display());
    Ok(())
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn render(sheet: &Sheet) -> String {
    let members: String = sheet
        .members
        .iter()
        .map(|m| {
            let label = if m.slot == sheet.main_slot {
                "主控"
            } else {
                "队员"
            };
            format!(
                "<div><small>0{}　{label}</small><b>{}</b><em>{} 星　/　{}</em></div>",
                m.slot,
                escape(m.name),
                m.stars,
                escape(m.element)
            )
        })
        .collect();
    let steps:String=sheet.steps.iter().enumerate().map(|(i,s)| {
        let actor=sheet.members[s.slot-1].name;
        format!("<li><i>{:02}</i><div><b>{}</b><mark>{}</mark><strong>{}</strong><p>{}</p></div></li>",i+1,escape(actor),escape(s.action),escape(&s.skill),escape(s.instruction))
    }).collect();
    let tip = sheet
        .tip
        .map(|t| format!("<aside><strong>临场应对</strong>{}</aside>", escape(t)))
        .unwrap_or_default();
    format!(
        include_str!("sheet.html"),
        css = include_str!("sheet.css"),
        main = escape(sheet.members[0].name),
        members = members,
        steps = steps,
        tip = tip,
        version = escape(sheet.data_version)
    )
}
