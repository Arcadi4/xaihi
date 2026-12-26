use super::{Failure, names};
use std::{collections::BTreeSet, fs, io::Write, path::Path};

const FILE: &str = ".xaihi/owned.txt";

#[derive(clap::Args, Default)]
pub(super) struct Inventory {
    /// Intersect the query with this workspace's .xaihi/owned.txt
    #[arg(long)]
    owned: bool,
    /// Create a local snapshot of the selected names (never overwrites)
    #[arg(long, conflicts_with_all = ["owned","add","remove","export","must"])]
    pub save_owned: bool,
    /// Add confirmed names to the snapshot
    #[arg(long, value_delimiter=',', conflicts_with_all=["rarity","include","exclude","must","export"])]
    add: Vec<String>,
    /// Remove names from the snapshot
    #[arg(long, value_delimiter=',', conflicts_with_all=["rarity","include","exclude","must","export"])]
    remove: Vec<String>,
}

pub(super) fn unknown(missing: &BTreeSet<&str>, known: &BTreeSet<&str>) -> String {
    let hints = missing
        .iter()
        .map(|name| {
            let near: Vec<_> = known
                .iter()
                .copied()
                .filter(|n| strsim::damerau_levenshtein(n, name) == 1)
                .take(4)
                .collect();
            if near.is_empty() {
                name.to_string()
            } else {
                format!("{name}（可能是 {}）", near.join("、"))
            }
        })
        .collect::<Vec<_>>();
    format!(
        "未识别干员 {}。候选只供核对，未确认前请从已识别名单中选队",
        hints.join("、")
    )
}

impl Inventory {
    pub(super) fn selection(owned: bool) -> Self {
        Self {
            owned,
            ..Self::default()
        }
    }

    pub fn editing(&self) -> bool {
        self.save_owned || !self.add.is_empty() || !self.remove.is_empty()
    }

    pub fn read_or_edit(
        &self,
        known: &BTreeSet<&str>,
    ) -> Result<Option<BTreeSet<String>>, Failure> {
        if !self.owned && self.add.is_empty() && self.remove.is_empty() {
            return Ok(None);
        }
        let text = fs::read_to_string(FILE)
            .map_err(|e| Failure::input(format!("{FILE}: {e}。首次建档用 --save-owned")))?;
        let add = names(&self.add);
        let remove = names(&self.remove);
        if !add.is_disjoint(&remove) {
            return Err(Failure::input("不能同时添加和移除同一干员"));
        }
        let missing = add
            .union(&remove)
            .copied()
            .filter(|n| !known.contains(n))
            .collect::<BTreeSet<_>>();
        if !missing.is_empty() {
            return Err(Failure::input(unknown(&missing, known)));
        }
        let mut held = BTreeSet::new();
        let mut updated = String::new();
        // Retain untouched lines verbatim, including whitespace and line endings.
        for line in text.split_inclusive('\n') {
            let name = line.trim();
            if !remove.contains(name) {
                updated.push_str(line);
                if !name.is_empty() {
                    held.insert(name);
                }
            }
        }
        let stale: Vec<_> = held.difference(known).copied().collect();
        if !stale.is_empty() {
            return Err(Failure::input(format!(
                "当前图鉴缺少 {}，请核对 {FILE} 或数据版本",
                stale.join("、")
            )));
        }
        let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
        for name in self.add.iter().map(|n| n.trim()) {
            if held.insert(name) {
                if !updated.is_empty() && !updated.ends_with('\n') {
                    updated.push_str(newline);
                }
                updated.push_str(name);
                updated.push_str(newline);
            }
        }
        if updated != text {
            self.save(&updated)?;
        }
        Ok(Some(held.into_iter().map(str::to_owned).collect()))
    }

    pub fn save(&self, text: &str) -> Result<(), Failure> {
        if self.save_owned && text.is_empty() {
            return Err(Failure::input("没有匹配的干员，未建档"));
        }
        let path = Path::new(FILE);
        let tmp = path.with_extension("tmp");
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(".xaihi")?;
            let mut f = fs::File::create_new(&tmp)?;
            let result = (|| {
                f.write_all(text.as_bytes())?;
                f.sync_all()?;
                if self.save_owned {
                    fs::hard_link(&tmp, path)
                } else {
                    fs::rename(&tmp, path)
                }
            })();
            if self.save_owned || result.is_err() {
                let _ = fs::remove_file(tmp);
            }
            result
        };
        write()
            .map_err(|e| Failure::input(format!("{FILE}: {e}。已有名单请用 --add / --remove")))?;
        eprintln!("已保存到 {FILE}");
        Ok(())
    }
}
