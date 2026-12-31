use super::{Failure, Groups, Roster, loadout};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(clap::Args)]
pub(super) struct Export {
    /// Write an offline .html or structured .json team sheet. Pass four names to --include, main first
    #[arg(long, requires = "include", conflicts_with = "rarity")]
    pub export: Option<PathBuf>,
    /// Repeat for each step, e.g. "米米诺/战技 标记同一目标"
    #[arg(long, requires = "export")]
    step: Vec<String>,
    /// Candidate equipment: operator/weapon/body/hands/accessory/accessory (use - to leave a slot open)
    #[arg(long, requires = "export")]
    loadout: Vec<String>,
    /// Recovery advice for the player
    #[arg(long, requires = "export")]
    tip: Option<String>,
}

#[derive(Deserialize)]
struct Skill {
    #[serde(rename = "type")]
    kind: usize,
    name: String,
    #[serde(default)]
    ids: Vec<String>,
}

#[derive(Serialize)]
pub(super) struct Member<'a> {
    pub(super) slot: usize,
    pub(super) name: &'a str,
    pub(super) stars: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) potential: Option<u8>,
    pub(super) element: &'a str,
    pub(super) source_ids: Vec<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) loadout: Option<loadout::Kit<'a>>,
}

#[derive(Clone, Serialize)]
pub(super) struct Step<'a> {
    pub(super) slot: usize,
    pub(super) action: &'a str,
    pub(super) skill: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) source_skill_ids: Vec<String>,
    pub(super) instruction: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) at_seconds: Option<f64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(super) situational: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) source_line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) skill_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) wait: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) segment: Option<usize>,
}

#[derive(Serialize)]
pub(super) struct Sheet<'a> {
    pub(super) schema: &'static str,
    pub(super) data_version: &'a str,
    pub(super) simulated: bool,
    pub(super) main_slot: usize,
    pub(super) members: Vec<Member<'a>>,
    pub(super) steps: Vec<Step<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) period_frames: Option<u32>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    pub(super) combo_priority: &'a [String],
    pub(super) tip: Option<&'a str>,
}

pub(super) const ACTIONS: [&str; 4] = ["普攻", "战技", "终结", "连携"];

pub(super) fn step<'a>(
    text: &'a str,
    team: &[Member],
    groups: &Groups,
) -> Result<Step<'a>, Failure> {
    let invalid = || {
        Failure::input(format!(
            "请按「队员名/战技 操作说明」填写步骤，可用普攻、战技、终结、连携。收到 {text}"
        ))
    };
    let (key, instruction) = text
        .trim()
        .split_once(char::is_whitespace)
        .unwrap_or((text.trim(), ""));
    let (key, at_seconds, situational) = match key.split_once('@') {
        None => (key, None, false),
        Some((key, "择机")) => (key, None, true),
        Some((key, t)) => {
            let time = t
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.)
                .ok_or_else(|| Failure::input("时间请用非负秒数或 @择机"))?;
            (key, Some(time), false)
        }
    };
    let (name, action) = key.split_once('/').ok_or_else(invalid)?;
    let member = team.iter().find(|m| m.name == name).ok_or_else(invalid)?;
    let kind = ACTIONS
        .iter()
        .position(|k| *k == action)
        .ok_or_else(invalid)?;
    let mut skill = None;
    let mut source_skill_ids = Vec::new();
    for card in &groups[name] {
        let skills: Vec<Skill> =
            serde_json::from_str(&card.skills).map_err(|e| Failure::input(e.to_string()))?;
        let mut matching = skills.into_iter().filter(|s| s.kind == kind);
        let Skill {
            name: current, ids, ..
        } = matching.next().ok_or_else(invalid)?;
        if current.is_empty()
            || matching.next().is_some()
            || skill.as_ref().is_some_and(|s| s != &current)
        {
            return Err(Failure::input(format!("{key} 技能名称缺失或有歧义")));
        }
        skill = Some(current);
        source_skill_ids.extend(ids);
    }
    source_skill_ids.sort_unstable();
    source_skill_ids.dedup();
    Ok(Step {
        slot: member.slot,
        action,
        skill: skill.ok_or_else(invalid)?,
        source_skill_ids,
        instruction: instruction.trim(),
        at_seconds,
        situational,
        source_line: None,
        skill_id: None,
        wait: None,
        segment: None,
    })
}

pub(super) fn members<'a>(
    include: &[String],
    groups: &Groups<'a>,
    kits: &mut std::collections::HashMap<String, loadout::Kit<'a>>,
    owned: Option<&super::inventory::Profile>,
) -> Result<Vec<Member<'a>>, Failure> {
    let mut members = Vec::new();
    for (index, name) in include.iter().enumerate() {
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
            potential: owned.and_then(|p| p.get(name.trim()).copied().flatten()),
            element: &first.element,
            loadout: kits.remove(name.trim()),
            source_ids: cards.iter().map(|c| c.id.as_str()).collect(),
        });
    }
    Ok(members)
}

pub(super) fn write(
    path: &Path,
    options: &Export,
    include: &[String],
    groups: &Groups,
    roster: &Roster,
    owned: Option<&super::inventory::Profile>,
) -> Result<(), Failure> {
    if groups.len() != 4 || include.len() != 4 || options.step.is_empty() {
        return Err(Failure::input(
            "用 --include 指定四位不同的可用干员（主控在前），用 --step 写出操作",
        ));
    }
    let mut kits = std::collections::HashMap::new();
    for spec in &options.loadout {
        loadout::resolve(&mut kits, spec, &roster.gear, groups)?;
    }
    let members = members(include, groups, &mut kits, owned)?;
    let steps: Vec<_> = options
        .step
        .iter()
        .map(|s| step(s, &members, groups))
        .collect::<Result<_, _>>()?;
    let timed = steps.iter().any(|s| s.at_seconds.is_some());
    if steps.windows(2).any(|w| {
        (w[0].situational && !w[1].situational)
            || w[0]
                .at_seconds
                .zip(w[1].at_seconds)
                .is_some_and(|(a, b)| a > b)
    }) || timed
        && steps
            .iter()
            .any(|s| !s.situational && s.at_seconds.is_none())
    {
        return Err(Failure::input(
            "常规步骤须全部按时间升序标秒或全部不标秒，择机步骤放最后",
        ));
    }
    let sheet = Sheet {
        schema: "xaihi.team.v1",
        data_version: &roster.version,
        simulated: false,
        main_slot: 1,
        members,
        steps,
        tip: options.tip.as_deref(),
        period_frames: None,
        combo_priority: &[],
    };
    save(path, &sheet)?;
    println!("已导出 {}", path.display());
    Ok(())
}

pub(super) fn save(path: &Path, sheet: &Sheet) -> Result<(), Failure> {
    let data = match path.extension().and_then(|ext| ext.to_str()) {
        Some("json") => {
            serde_json::to_string_pretty(sheet).map_err(|e| Failure::input(e.to_string()))?
        }
        Some("html") => render(sheet),
        _ => return Err(Failure::input("导出文件名应以 .html 或 .json 结尾")),
    };
    File::create_new(path)
        .and_then(|mut f| f.write_all(data.as_bytes()))
        .map_err(|e| Failure::input(format!("{}: {e}", path.display())))?;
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
    let timeline = timeline(sheet);
    let gear = equipment(sheet);
    let notes: String = sheet
        .steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let actor = sheet.members[s.slot - 1].name;
            format!(
                "<li id='note-{}'><i>{:02}</i><div><b>{}</b> · {}　{}</div></li>",
                i + 1,
                i + 1,
                escape(actor),
                escape(&s.skill),
                escape(s.instruction)
            )
        })
        .collect();
    let mut tip = sheet
        .tip
        .map(|t| format!("<aside><strong>临场应对</strong>{}</aside>", escape(t)))
        .unwrap_or_default();
    if !sheet.combo_priority.is_empty() {
        tip += &format!(
            "<aside><strong>同帧连携优先级</strong>{}</aside>",
            escape(&sheet.combo_priority.join(" → "))
        );
    }
    format!(
        include_str!("sheet.html"),
        css = include_str!("sheet.css"),
        main = escape(sheet.members[0].name),
        members = members,
        timeline = timeline,
        gear = gear,
        notes = notes,
        tip = tip,
        version = escape(sheet.data_version)
    )
}

fn timeline(sheet: &Sheet) -> String {
    let label = if sheet.period_frames.is_some() {
        "计划起手 · 帧"
    } else if sheet.steps.iter().any(|s| s.at_seconds.is_some()) {
        "计划起手 · 秒"
    } else {
        "触发顺序"
    };
    let mut html = String::new();
    for (page, chunk) in sheet.steps.chunks(6).enumerate() {
        html.push_str(&format!(
            "<div class='scroll'><table class='axis'><thead><tr><th>{label}</th>"
        ));
        for (i, s) in chunk.iter().enumerate() {
            let tick = if s.situational {
                "择机".to_string()
            } else if let Some(t) = s.at_seconds {
                if sheet.period_frames.is_some() {
                    format!("{:.0} f", t * f64::from(super::axis::FPS))
                } else {
                    format!("{t} s")
                }
            } else {
                format!("{:02}", page * 6 + i + 1)
            };
            html.push_str(&format!("<th>{tick}</th>"));
        }
        html.push_str("</tr></thead><tbody>");
        for m in &sheet.members {
            html.push_str(&format!("<tr><th>{}</th>", escape(m.name)));
            for (i, s) in chunk.iter().enumerate() {
                if s.slot == m.slot {
                    html.push_str(&format!(
                        "<td><a href='#note-{}' data-action='{}'>{}<b>{}</b></a></td>",
                        page * 6 + i + 1,
                        escape(s.action),
                        escape(s.action),
                        escape(&s.skill)
                    ));
                } else {
                    html.push_str("<td></td>");
                }
            }
            html.push_str("</tr>");
        }
        html.push_str("</tbody></table></div>");
    }
    html
}

fn equipment(sheet: &Sheet) -> String {
    if sheet.members.iter().all(|m| m.loadout.is_none()) {
        return String::new();
    }
    let mut html = String::from(
        "<h2>候选配装 <span>LOADOUT　 /　 未核对库存</span></h2><div class='scroll'><table class='kit'><thead><tr><th>干员</th>",
    );
    for label in loadout::LABELS {
        html.push_str(&format!("<th>{label}</th>"));
    }
    html.push_str("</tr></thead><tbody>");
    for m in &sheet.members {
        let Some(items) = &m.loadout else {
            continue;
        };
        let level = items
            .iter()
            .flatten()
            .filter_map(|i| i.level)
            .max()
            .map(|v| format!(" Lv.{v}+"))
            .unwrap_or_default();
        html.push_str(&format!(
            "<tr><th>{}<small>{level}</small></th>",
            escape(m.name)
        ));
        for item in items {
            html.push_str(&format!(
                "<td>{}</td>",
                item.map(|i| escape(&i.name)).unwrap_or_else(|| "—".into())
            ));
        }
        html.push_str("</tr>");
    }
    html.push_str("</tbody></table></div>");
    html
}
