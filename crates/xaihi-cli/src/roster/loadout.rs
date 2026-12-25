use super::{Card, Failure};
use std::collections::HashMap;
use xaihi_pack::xaip::GearItem;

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
    groups: &HashMap<&str, Vec<&Card>>,
    filter: &str,
) -> Result<(), Failure> {
    available(items)?;
    if order.is_empty() {
        return Err(Failure::input("没有符合条件的干员"));
    }
    println!("武器按类型匹配，列出上游技能 ID 与装备属性。未核对库存、等级和被动条件。");
    for name in order {
        let mut weapons: Vec<_> = items
            .iter()
            .filter(|item| accepts(item, 0, &groups[name]))
            .map(|item| format!("{}　{}", item.name, item.traits))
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

pub fn resolve<'a>(
    specs: &[String],
    items: &'a [GearItem],
    groups: &HashMap<&str, Vec<&Card>>,
) -> Result<HashMap<String, Kit<'a>>, Failure> {
    let mut kits = HashMap::new();
    for spec in specs {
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
    }
    Ok(kits)
}
