//! Offline team selection, independent of simulation packs.
pub(crate) mod axis;
mod inventory;
mod links;
pub(crate) mod loadout;
mod mechanics;
mod sheet;
pub(crate) mod tui;

use crate::Failure;
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
};
use xaihi_pack::xaip::{Card, Roster, View, XaipPackSource};

type Groups<'a> = HashMap<&'a str, Vec<&'a Card>>;

pub(super) fn migrate_legacy_inventory() -> Result<(), Failure> {
    inventory::migrate_legacy()
}

#[derive(clap::Args)]
pub(super) struct Options {
    /// AKEData directory (default user cache, XDG_CACHE_HOME/xaihi/ake)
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
    /// Only print names
    #[arg(long, help_heading = "Output")]
    names: bool,
    /// Shortlist a large pool. Then use --include alone for skills and team links
    #[arg(long, help_heading = "Output", conflicts_with = "combo_only")]
    overview: bool,
    /// Only show combo skills
    #[arg(long, help_heading = "Output")]
    combo_only: bool,
    /// Include normal attacks, skill names, source IDs and profession/weapon codes
    #[arg(long, hide = true, conflicts_with_all = ["compact", "overview", "mechanics"])]
    full: bool,
    #[arg(long, hide = true)]
    compact: bool,
    /// Static skill evidence, including conditional state operations in --mechanics=json
    #[arg(long, help_heading = "Output", value_enum, num_args = 0..=1,
          default_missing_value = "text", require_equals = true,
          conflicts_with_all = ["overview", "names", "export", "gear_options", "save_owned", "add", "remove"])]
    mechanics: Option<mechanics::Format>,
    /// Only team links, optionally as JSON
    #[arg(long, value_enum, hide = true, num_args = 0..=1, default_missing_value = "text", require_equals = true,
          conflicts_with_all = ["overview", "names", "full", "mechanics", "export", "gear_options", "save_owned", "add", "remove"])]
    links: Option<links::Format>,
    /// List all compatible weapons and armor/accessories matching one name fragment (or all)
    #[arg(long, help_heading="Output", requires="include", conflicts_with_all=["export","add","remove","save_owned","names"])]
    gear_options: Option<String>,
    #[command(flatten, next_help_heading = "Local collection")]
    inventory: inventory::Inventory,
    #[command(flatten, next_help_heading = "Team sheet")]
    sheet: sheet::Export,
}

impl Options {
    fn audit(&self) -> Option<mechanics::Format> {
        self.mechanics
            .filter(|f| !matches!(f, mechanics::Format::Text))
    }
}

fn cached(cache: Option<&Path>, view: View) -> Result<Roster, Failure> {
    let mut args = vec![
        cache
            .map(Path::to_path_buf)
            .unwrap_or_else(crate::refresh::cache_for_read)
            .join("roster.json")
            .into_os_string(),
    ];
    let flags = match view {
        View::Full => &[][..],
        View::Sheet => &["sheet"],
        View::Mechanics => &["mechanics"],
        View::Overview => &["overview"],
        View::Compact => &["compact"],
        View::Combo => &["combo"],
        View::ComboCompact => &["combo", "compact"],
    };
    args.extend(flags.iter().map(std::ffi::OsString::from));
    let out = crate::refresh::worker("cards", include_str!("../../../tools/ake/cards.py"), &args)?;
    serde_json::from_slice(&out).map_err(|e| {
        Failure::input(format!(
            "invalid roster.json ({e}), run data refresh --offline"
        ))
    })
}

fn names(values: &[String]) -> BTreeSet<&str> {
    values.iter().map(|s| s.trim()).collect()
}

fn load(options: &Options, bundle: Option<&Path>) -> Result<Roster, Failure> {
    let view = match (options.overview, options.combo_only, !options.full) {
        _ if options.sheet.export.is_some() || options.gear_options.is_some() => View::Sheet,
        _ if options.audit().is_some() => View::Mechanics,
        (true, _, _) => View::Overview,
        (_, true, true) => View::ComboCompact,
        (_, true, false) => View::Combo,
        (_, false, true) => View::Compact,
        _ => View::Full,
    };
    read(bundle, options.cache.as_deref(), view)
}

pub(super) fn read(
    bundle: Option<&Path>,
    cache: Option<&Path>,
    view: View,
) -> Result<Roster, Failure> {
    match (bundle, cache) {
        (Some(_), Some(_)) => Err(Failure::input(
            "--cache and --bundle select different sources",
        )),
        (Some(path), None) => XaipPackSource::open(path)
            .and_then(|source| source.roster(view))
            .map_err(|e| Failure::input(e.to_string())),
        (None, cache) => cached(cache, view),
    }
}

pub(super) fn run(options: &Options, bundle: Option<&Path>) -> Result<(), Failure> {
    let roster = load(options, bundle)?;
    let known: BTreeSet<_> = roster.cards.iter().map(|c| c.name.as_str()).collect();
    let owned = options.inventory.read_or_edit(&known)?;
    let include = names(&options.include);
    let mut missing = include.clone();
    let must = names(&options.must);
    let exclude = names(&options.exclude);
    let mut order = Vec::new();
    let mut groups = Groups::new();
    for card in &roster.cards {
        let name = card.name.as_str();
        missing.remove(name);
        missing.remove(card.id.as_str());
        let selected = (options.rarity.is_empty() && include.is_empty())
            || options.rarity.contains(&card.stars)
            || include.contains(name)
            || include.contains(card.id.as_str());
        if selected
            && owned.as_ref().is_none_or(|set| set.contains_key(name))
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
        if order.is_empty() || options.inventory.save_owned || options.sheet.export.is_some() {
            return Err(Failure::input(warning));
        }
        eprintln!("{warning}。以下仅列已识别的干员。");
    }
    for name in must.union(&exclude) {
        if !known.contains(name) {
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
    if options.inventory.save_owned {
        if include.is_empty() && options.rarity.is_empty() {
            return Err(Failure::input("请用 --include 或 --rarity 指定持有范围"));
        }
        let text: String = order.iter().map(|name| format!("{name}\n")).collect();
        options.inventory.save(&text)?;
    }
    if let Some(filter) = &options.gear_options {
        return loadout::list(&roster.gear, &order, &groups, filter);
    }
    if let Some(path) = &options.sheet.export {
        return sheet::write(
            path,
            &options.sheet,
            &options.include,
            &groups,
            &roster,
            owned.as_ref(),
        );
    }
    if options.names || options.inventory.editing() {
        println!("名单（{}） {}", order.len(), order.join("、"));
        return Ok(());
    }
    if order.is_empty() {
        return Err(Failure::input("no matching operators"));
    }
    if let Some(format) = options.audit() {
        return mechanics::show(format, &roster, &order, &groups, &must, options.combo_only);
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
    if let Some(profile) = &owned {
        let levels = order
            .iter()
            .filter_map(|&name| {
                profile
                    .get(name)
                    .copied()
                    .flatten()
                    .map(|p| format!("{name} P{p}"))
            })
            .collect::<Vec<_>>();
        if !levels.is_empty() {
            lines.push(format!("已设置潜能   {}", levels.join("、")));
        }
    }
    if options.overview {
        lines.push(
            "战技与终结仅列部分字面关键词，不代表可用。选定后用 --include 名单 核对技能。".into(),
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
    if options.links.is_some()
        || (!options.full && !options.overview && (2..=6).contains(&order.len()))
    {
        let team = xaihi_pack::relations::Team::select(
            order.iter().flat_map(|n| groups[n].iter().copied()),
            options.combo_only,
        )
        .map_err(|e| Failure::input(e.to_string()))?;
        if matches!(options.links, Some(links::Format::Json)) {
            println!(
                "{}",
                serde_json::json!({
                    "schema":"xaihi.links.v1", "simulated":false, "version":roster.version, "rank":roster.rank,
                    "names":order, "required":must, "comboOnly":options.combo_only,
                    "combos":team.combos(), "incomplete":team.incomplete
                })
            );
            return Ok(());
        }
        links::append(&team, &mut lines, options.links.is_some());
        if options.links.is_some() {
            println!("{}", lines.join("\n"));
            return Ok(());
        }
    }
    for name in order {
        lines.push(format!("【{name}】"));
        append_variants(&mut lines, &groups[name], !options.full);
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
