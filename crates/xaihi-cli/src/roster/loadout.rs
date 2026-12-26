use super::{Card, Failure, Groups};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};
use xaihi_pack::xaip::{GearItem, Passive, SetBonus, View};

pub const LABELS: [&str; 5] = ["武器", "护甲", "护手", "配件Ⅰ", "配件Ⅱ"];
pub type Kit<'a> = [Option<&'a GearItem>; 5];

fn accepts(item: &GearItem, index: usize, variants: &[&Card]) -> bool {
    match index {
        0 => variants.iter().all(|card| item.weapon == Some(card.weapon)),
        _ => item.part == Some([0, 0, 1, 2, 2][index]),
    }
}

fn available(items: &[GearItem]) -> Result<(), Failure> {
    if items.is_empty() {
        return Err(Failure::input(
            "缺少装备图鉴，请重建 XAIP 或对本地缓存执行 data refresh --offline",
        ));
    }
    Ok(())
}

pub fn list(
    items: &[GearItem],
    order: &[&str],
    groups: &Groups,
    filter: &str,
) -> Result<(), Failure> {
    available(items)?;
    if order.is_empty() {
        return Err(Failure::input("没有符合条件的干员"));
    }
    println!(
        "武器按类型匹配，列出词条和装备属性，data gear 名称 可查数值与条件。未核对库存、等级和被动条件。"
    );
    for name in order {
        let mut weapons: Vec<_> = items
            .iter()
            .filter(|item| accepts(item, 0, &groups[name]))
            .map(|item| {
                let names: Vec<_> = item
                    .facts
                    .iter()
                    .flat_map(|f| &f.skills)
                    .filter_map(|s| s.levels.values().next())
                    .map(|v| v.name.as_str())
                    .filter(|v| !v.is_empty())
                    .collect();
                let text = if names.is_empty() {
                    item.traits.clone()
                } else {
                    names.join(" / ")
                };
                format!("{}　{}", item.name, text)
            })
            .collect();
        weapons.sort();
        println!("【{name} · 武器】\n{}", weapons.join("\n"));
    }
    let mut parts: Vec<_> = items
        .iter()
        .filter(|item| item.part.is_some() && (filter == "all" || item.name.contains(filter)))
        .collect();
    parts.sort_by_key(|i| (i.part, &i.name));
    for item in parts {
        if let Some(label) = item
            .part
            .and_then(|p| ["护甲", "护手", "配件"].get(p as usize))
        {
            let level = item
                .level
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".into());
            println!("{label}　{}　Lv.{level}　{}", item.name, item.traits);
        }
    }
    Ok(())
}

/// Resolve unordered equipment using catalog types. The two accessory slots keep input order.
pub(super) fn auto<'a>(
    name: &str,
    pieces: &[(usize, &str)],
    items: &'a [GearItem],
    groups: &Groups,
    line: usize,
) -> Result<Kit<'a>, (usize, String)> {
    let cards = groups
        .get(name)
        .ok_or_else(|| (line, format!("配装干员不在队伍中 {name}")))?;
    available(items).map_err(|e| (line, e.message))?;
    let mut kit = [None; 5];
    for &(n, key) in pieces {
        let mut candidates = items
            .iter()
            .filter(|item| item.name == key || item.id == key);
        let item = candidates
            .next()
            .ok_or_else(|| (n, format!("未知装备 {key}")))?;
        if candidates.next().is_some() {
            return Err((n, format!("装备重名，请使用 ID {key}")));
        }
        let slot = (0..5)
            .find(|&i| kit[i].is_none() && accepts(item, i, cards))
            .ok_or_else(|| {
                (
                    n,
                    format!("{name} 无适配空槽 {key}，请检查武器类型和重复部位"),
                )
            })?;
        kit[slot] = Some(item);
    }
    Ok(kit)
}

pub fn resolve<'a>(
    kits: &mut HashMap<String, Kit<'a>>,
    spec: &str,
    items: &'a [GearItem],
    groups: &Groups,
) -> Result<(), Failure> {
    available(items)?;
    let mut fields = spec.split('/').map(str::trim);
    let name = fields.next().unwrap();
    let cards = groups
        .get(name)
        .ok_or_else(|| Failure::input(format!("配装干员不在队伍中 {name}")))?;
    let mut kit = [None; 5];
    if fields.clone().count() != 5 || kits.contains_key(name) {
        return Err(Failure::input(
            "每人限一条配装，按 干员/武器/护甲/护手/配件/配件 填写，空位用 -",
        ));
    }
    for (index, value) in fields.enumerate() {
        if value == "-" {
            continue;
        }
        let mut found = items
            .iter()
            .filter(|i| (i.name == value || i.id == value) && accepts(i, index, cards));
        kit[index] = Some(found.next().ok_or_else(|| {
            Failure::input(format!("{name} 的{}不存在或不适配 {value}", LABELS[index]))
        })?);
        if found.next().is_some() {
            return Err(Failure::input(format!("{value} 重名，请用装备 ID")));
        }
    }
    kits.insert(name.to_owned(), kit);
    Ok(())
}

#[derive(clap::Args)]
pub(crate) struct Query {
    #[arg(required = true)]
    items: Vec<String>,
    /// Reference rank for each weapon trait, not the player's weapon level
    #[arg(long, default_value_t=1, value_parser=clap::value_parser!(u32).range(1..))]
    rank: u32,
    #[arg(long)]
    cache: Option<PathBuf>,
}

fn passive(skill: &Passive, rank: u32) -> Value {
    let row = skill.levels.get(&rank);
    json!({"id":skill.id,"rank":rank,"effect":row,
           "resolved":row.is_some_and(|v| !v.text.is_empty() && !v.text.contains('{'))})
}

fn bonus(b: &SetBonus) -> Value {
    json!({"id":b.id, "name":b.name, "required":b.count, "passive":passive(&b.skill,b.rank)})
}

pub(crate) fn query(opts: &Query, bundle: Option<&Path>) -> Result<(), Failure> {
    let roster = super::read(bundle, opts.cache.as_deref(), View::Sheet)?;
    available(&roster.gear)?;
    let mut results = Vec::new();
    for key in &opts.items {
        let mut found = roster
            .gear
            .iter()
            .filter(|x| &x.id == key || &x.name == key);
        let item = found
            .next()
            .ok_or_else(|| Failure::input(format!("未知装备 {key}")))?;
        if found.next().is_some() {
            return Err(Failure::input(format!("装备重名，请使用 ID {key}")));
        }
        let f = item
            .facts
            .as_ref()
            .ok_or_else(|| Failure::input("旧图鉴没有被动证据，请重建"))?;
        results.push(
            json!({"item": item, "attributes":f.modifiers, "suit":f.suit,
            "bonuses":f.bonuses.iter().map(bonus).collect::<Vec<_>>(),
            "skills":f.skills.iter().map(|s| passive(s,opts.rank)).collect::<Vec<_>>() }),
        );
    }
    println!(
        "{}",
        json!({"schema":"xaihi.gear.v1","version":roster.version,"simulated":false,
        "note":"武器各词条按指定等级查表，套装按原表等级。未核对实际养成、库存或战斗触发。", "items":results})
    );
    Ok(())
}

/// Count pieces on this wearer only. A met threshold says nothing about combat conditions.
pub(super) fn inspect(kit: &Kit) -> Value {
    let mut counts = BTreeMap::new();
    let mut missing = Vec::new();
    let mut bonuses = BTreeMap::new();
    for item in kit.iter().flatten() {
        let Some(facts) = &item.facts else {
            missing.push(&item.id);
            continue;
        };
        if let Some(id) = &facts.suit {
            *counts.entry(id).or_insert(0usize) += 1;
            if facts.bonuses.is_empty() {
                missing.push(&item.id);
            }
            for b in &facts.bonuses {
                bonuses.insert((&b.id, b.count, &b.skill.id), b);
            }
        }
    }
    let sets: Vec<_> = bonuses
        .values()
        .map(|b| {
            let pieces = counts.get(&b.id).copied().unwrap_or(0);
            let mut value = bonus(b);
            value["pieces"] = json!(pieces);
            value["thresholdMet"] = json!(pieces >= b.count);
            value
        })
        .collect();
    json!({"slots":kit.iter().map(|x| x.map(|i| &i.name)).collect::<Vec<_>>(),
            "sets":sets, "missing":missing})
}
