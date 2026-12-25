//! Offline team selection, independent of simulation packs.
use crate::Failure;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    process::Command,
};
use xaihi_pack::xaip::{Card, View, XaipPackSource};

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

pub(super) fn run(options: &Options, bundle: Option<&Path>) -> Result<(), Failure> {
    if let Some(path) = bundle {
        if options.cache.is_some() {
            return Err(Failure::input(
                "--cache and --bundle select different sources",
            ));
        }
        return from_bundle(options, path);
    }
    let mut cmd = Command::new("python3");
    cmd.args(["-I", "-c", include_str!("../../../tools/ake/roster.py")]);
    if let Some(path) = &options.cache {
        cmd.arg("--cache").arg(path);
    }
    for stars in &options.rarity {
        cmd.arg("--rarity").arg(stars.to_string());
    }
    for (flag, names) in [
        ("include", &options.include),
        ("must", &options.must),
        ("exclude", &options.exclude),
    ] {
        for name in names {
            cmd.arg(format!("--{flag}={}", name.trim()));
        }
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
    let status = cmd
        .status()
        .map_err(|e| Failure::input(format!("roster requires python3: {e}")))?;
    if !status.success() {
        return Err(Failure::input("local roster query failed"));
    }
    Ok(())
}

fn names(values: &[String]) -> BTreeSet<&str> {
    values.iter().map(|s| s.trim()).collect()
}

fn from_bundle(options: &Options, path: &Path) -> Result<(), Failure> {
    let view = match (options.overview, options.combo_only, options.compact) {
        (true, _, _) => View::Overview,
        (_, true, true) => View::ComboCompact,
        (_, true, false) => View::Combo,
        (_, false, true) => View::Compact,
        _ => View::Full,
    };
    let roster = XaipPackSource::open(path)
        .and_then(|source| source.roster(view))
        .map_err(|e| Failure::input(e.to_string()))?;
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
        if selected && !exclude.contains(name) {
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
        return Err(Failure::input(format!(
            "unknown roster names or IDs: {}",
            missing.into_iter().collect::<Vec<_>>().join(", ")
        )));
    }
    for name in must.union(&exclude) {
        if !roster.cards.iter().any(|c| c.name == *name) {
            return Err(Failure::input(format!("未知干员名 {name}")));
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
