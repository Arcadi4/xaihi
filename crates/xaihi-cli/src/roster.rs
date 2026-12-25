//! Offline team selection, independent of simulation packs.
mod inventory;
mod loadout;
mod sheet;

use crate::Failure;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    process::Command,
};
use xaihi_pack::xaip::{Card, Roster, View, XaipPackSource};

#[derive(clap::Args)]
pub(super) struct Options {
    /// Local AKEData directory (default .xaihi/ake)
    #[arg(long)]
    cache: Option<PathBuf>,
    /// Include all operators of these rarities
    #[arg(long, value_delimiter = ',')]
    rarity: Vec<u8>,
    /// Include these additional names or IDs
    #[arg(long, value_delimiter = ',')]
    include: Vec<String>,
    /// Require owned operators by name (does not expand inventory)
    #[arg(long, value_delimiter = ',')]
    must: Vec<String>,
    /// Exclude operators by name
    #[arg(long, value_delimiter = ',')]
    exclude: Vec<String>,
    #[command(flatten)]
    inventory: inventory::Inventory,
    /// Only print names
    #[arg(long)]
    names: bool,
    /// Write an offline .html or structured .json team sheet. Pass four names to --include, main first
    #[arg(long, requires = "include", conflicts_with = "rarity")]
    export: Option<PathBuf>,
    /// Repeat for each step, e.g. "米米诺/战技 标记同一目标"
    #[arg(long, requires = "export")]
    step: Vec<String>,
    /// Candidate equipment: operator/weapon/body/hands/accessory/accessory (use - to leave a slot open)
    #[arg(long, requires = "export")]
    loadout: Vec<String>,
    /// List compatible weapons and equipment matching a name fragment (all for everything)
    #[arg(long, requires="include", conflicts_with_all=["export","add","remove","save_owned","names"])]
    gear_options: Option<String>,
    /// Recovery advice for the player
    #[arg(long, requires = "export")]
    tip: Option<String>,
    /// Show combos and keyword hints for shortlisting, then query full text
    #[arg(long, conflicts_with = "combo_only")]
    overview: bool,
    /// Only show combo skills
    #[arg(long)]
    combo_only: bool,
    /// Omit normal attacks and raw profession/weapon codes
    #[arg(long)]
    compact: bool,
}

fn cached(options: &Options) -> Result<Roster, Failure> {
    let mut cmd = Command::new("python3");
    cmd.args(["-I", "-c", include_str!("../../../tools/ake/roster.py")]);
    if let Some(path) = &options.cache {
        cmd.arg("--cache").arg(path);
    }
    cmd.arg("--cards");
    if options.export.is_some() || options.gear_options.is_some() {
        cmd.arg("--sheet");
    }
    if options.overview {
        cmd.arg("--overview");
    }
    if options.combo_only {
        cmd.arg("--combo-only");
    }
    if options.compact {
        cmd.arg("--compact");
    }
    let out = cmd
        .output()
        .map_err(|e| Failure::input(format!("roster requires python3: {e}")))?;
    if !out.status.success() {
        return Err(Failure::input(String::from_utf8_lossy(&out.stderr).trim()));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| {
        Failure::input(format!(
            "invalid roster.json ({e}), run data refresh --offline"
        ))
    })
}

fn names(values: &[String]) -> BTreeSet<&str> {
    values.iter().map(|s| s.trim()).collect()
}

pub(super) fn run(options: &Options, bundle: Option<&Path>) -> Result<(), Failure> {
    let view = match (options.overview, options.combo_only, options.compact) {
        _ if options.export.is_some() || options.gear_options.is_some() => View::Sheet,
        (true, _, _) => View::Overview,
        (_, true, true) => View::ComboCompact,
        (_, true, false) => View::Combo,
        (_, false, true) => View::Compact,
        _ => View::Full,
    };
    let roster = match (bundle, &options.cache) {
        (Some(_), Some(_)) => {
            return Err(Failure::input(
                "--cache and --bundle select different sources",
            ));
        }
        (Some(path), _) => XaipPackSource::open(path)
            .and_then(|source| source.roster(view))
            .map_err(|e| Failure::input(e.to_string()))?,
        (None, _) => cached(options)?,
    };
    let known: BTreeSet<_> = roster.cards.iter().map(|c| c.name.as_str()).collect();
    let owned = options.inventory.load(&known)?;
    let include = names(&options.include);
    let mut missing = include.clone();
    let must = names(&options.must);
    let exclude = names(&options.exclude);
    let mut order = Vec::new();
    let mut groups = std::collections::HashMap::<&str, Vec<&Card>>::new();
    for card in &roster.cards {
        let name = card.name.as_str();
        missing.remove(name);
        missing.remove(card.id.as_str());
        let selected = (options.rarity.is_empty() && include.is_empty())
            || options.rarity.contains(&card.stars)
            || include.contains(name)
            || include.contains(card.id.as_str());
        if selected
            && owned.as_ref().is_none_or(|set| set.contains(name))
            && !exclude.contains(name)
        {
            groups
                .entry(name)
                .or_insert_with(|| {
                    order.push(name);
                    Vec::new()
                })
                .push(card);
        }
    }
    if !missing.is_empty() {
        let warning = inventory::unknown(&missing, &known);
        if order.is_empty() || options.inventory.save_owned || options.export.is_some() {
            return Err(Failure::input(warning));
        }
        eprintln!("{warning}。以下仅列已识别的干员。");
    }
    for name in must.union(&exclude) {
        if !roster.cards.iter().any(|c| c.name == *name) {
            return Err(Failure::input(inventory::unknown(
                &BTreeSet::from([*name]),
                &known,
            )));
        }
        if must.contains(name) && exclude.contains(name) {
            return Err(Failure::input(format!("必带与禁用冲突 {name}")));
        }
        if must.contains(name) && !groups.contains_key(name) {
            return Err(Failure::input(format!("持有范围缺少必带 {name}")));
        }
    }
    if must.len() > 4 {
        return Err(Failure::input("必带超过四人"));
    }
    if options.inventory.editing() {
        if options.inventory.save_owned && include.is_empty() && options.rarity.is_empty() {
            return Err(Failure::input("请用 --include 或 --rarity 指定持有范围"));
        }
        options.inventory.save(&order)?;
    }
    if let Some(filter) = &options.gear_options {
        return loadout::list(&roster.gear, &order, &groups, filter);
    }
    if let Some(path) = &options.export {
        return sheet::write(path, options, &groups, &roster);
    }
    if options.names || options.inventory.editing() {
        println!("名单（{}） {}", order.len(), order.join("、"));
        return Ok(());
    }
    if order.is_empty() {
        return Err(Failure::input("no matching operators"));
    }
    let mut lines = vec![
        format!(
            "本地技能说明 {} · {} 个名字 · 同名记录为备选，勿重复上阵。未模拟。",
            roster.version,
            order.len()
        ),
        format!(
            "SkillPatchTable 等级{} 各分支基础值，非整组冷却。",
            roster.rank
        ),
    ];
    if options.overview {
        lines.push(
            "战技与终结仅列部分字面关键词，不代表可用。选定后用 --include 名单 --compact 查原文。"
                .into(),
        );
    }
    let members = order
        .iter()
        .map(|n| {
            if must.contains(n) {
                format!("{n}(必带)")
            } else {
                n.to_string()
            }
        })
        .collect::<Vec<_>>();
    lines.push(format!("名单 {}", members.join("、")));
    for name in order {
        lines.push(format!("【{name}】"));
        append_variants(
            &mut lines,
            &groups[name],
            options.compact || options.overview,
        );
    }
    println!("{}", lines.join("\n"));
    Ok(())
}

fn append_variants(lines: &mut Vec<String>, variants: &[&Card], compact: bool) {
    let mut seen = Vec::new();
    for card in variants {
        let facts = (
            card.stars,
            &card.element,
            card.profession,
            card.weapon,
            &card.skills,
        );
        if let Some((_, ids)) = seen.iter_mut().find(|(key, _)| *key == facts) {
            let ids: &mut Vec<&str> = ids;
            ids.push(&card.id);
        } else {
            seen.push((facts, vec![card.id.as_str()]));
        }
    }
    for ((stars, element, role, weapon, skills), ids) in seen {
        let mut header = format!("{stars}星 {element}");
        if !compact {
            header.push_str(&format!(
                " profession={role} weaponType={weapon} {}",
                ids.join(",")
            ));
        }
        lines.push(header);
        if !skills.is_empty() {
            lines.push(skills.clone());
        }
    }
}
