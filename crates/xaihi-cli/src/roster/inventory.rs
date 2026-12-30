use super::{Failure, names};
use std::{
    collections::BTreeSet,
    fs,
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
};

const FILE: &str = ".xaihi/owned.txt";

#[derive(clap::Args, Default)]
pub(super) struct Inventory {
    /// Intersect the query with the user's shared operator roster
    #[arg(long)]
    owned: bool,
    /// Create the shared operator roster from the selected names (never overwrites)
    #[arg(long, conflicts_with_all = ["owned","add","remove","export","must"])]
    pub save_owned: bool,
    /// Add confirmed names to the shared operator roster
    #[arg(long, value_delimiter=',', conflicts_with_all=["rarity","include","exclude","must","export"])]
    add: Vec<String>,
    /// Remove names from the shared operator roster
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
        let source = read_path();
        let text = fs::read_to_string(&source).map_err(|e| {
            Failure::input(format!(
                "{}: {e}。首次建档用 --save-owned",
                source.display()
            ))
        })?;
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
        let legacy = crate::user_dirs::legacy_owned_file();
        let path = write_path();
        if self.save_owned && legacy.exists() && !path.exists() {
            return Err(Failure::input(format!(
                "已有工作区名单 {}，请先用 --owned 查询，再用 --add / --remove 更新",
                legacy.display()
            )));
        }
        let tmp = path.with_extension("tmp");
        let write = || -> std::io::Result<()> {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut f = fs::File::create_new(&tmp)?;
            let result = (|| {
                f.write_all(text.as_bytes())?;
                f.sync_all()?;
                if self.save_owned {
                    fs::hard_link(&tmp, &path)
                } else {
                    fs::rename(&tmp, &path)
                }
            })();
            if self.save_owned || result.is_err() {
                let _ = fs::remove_file(tmp);
            }
            result
        };
        write().map_err(|e| {
            Failure::input(format!(
                "{}: {e}。已有名单请用 --add / --remove",
                path.display()
            ))
        })?;
        eprintln!("已保存到 {}", path.display());
        Ok(())
    }
}

pub(super) fn migrate_legacy() -> Result<(), Failure> {
    let Some(path) = crate::user_dirs::owned_file() else {
        return Ok(());
    };
    let legacy = crate::user_dirs::legacy_owned_file();
    migrate_file(&path, &legacy)
}

fn migrate_file(path: &Path, legacy: &Path) -> Result<(), Failure> {
    if path.exists() || !legacy.is_file() {
        return Ok(());
    }
    let content = fs::read(legacy).map_err(|error| {
        Failure::input(format!(
            "无法读取旧持有名单 {}（{error}）",
            legacy.display()
        ))
    })?;
    let parent = path
        .parent()
        .ok_or_else(|| Failure::input(format!("全局持有名单路径无效：{}", path.display())))?;
    fs::create_dir_all(parent).map_err(|error| {
        Failure::input(format!(
            "无法创建全局配置目录 {}（{error}）",
            parent.display()
        ))
    })?;
    let tmp = path.with_file_name(format!(".owned.txt.{}.tmp", std::process::id()));
    let result = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(&content)?;
        file.sync_all()?;
        let linked = fs::hard_link(&tmp, path);
        let _ = fs::remove_file(&tmp);
        match linked {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(error),
        }
    })();
    result.map_err(|error| {
        let _ = fs::remove_file(&tmp);
        Failure::input(format!(
            "无法迁移旧持有名单 {} 到 {}（{error}）",
            legacy.display(),
            path.display()
        ))
    })?;
    if path.exists() {
        eprintln!("已保留旧名单，并复制到 {}", path.display());
    }
    Ok(())
}

fn read_path() -> PathBuf {
    let global = crate::user_dirs::owned_file();
    if let Some(path) = global.as_ref().filter(|path| path.is_file()) {
        return path.to_path_buf();
    }
    let legacy = crate::user_dirs::legacy_owned_file();
    if legacy.is_file() {
        legacy
    } else {
        global.unwrap_or_else(|| Path::new(FILE).to_path_buf())
    }
}

fn write_path() -> PathBuf {
    crate::user_dirs::owned_file().unwrap_or_else(|| Path::new(FILE).to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::migrate_file;
    use std::fs;

    #[test]
    fn legacy_roster_is_copied_and_kept() {
        let root =
            std::env::temp_dir().join(format!("xaihi-owned-migration-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let global = root.join("config/xaihi/owned.txt");
        let legacy = root.join("project/.xaihi/owned.txt");
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        fs::write(&legacy, "甲\r\n乙\r\n").unwrap();
        migrate_file(&global, &legacy).unwrap();
        assert_eq!(fs::read(&global).unwrap(), fs::read(&legacy).unwrap());
        assert!(legacy.is_file());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn existing_global_roster_is_never_overwritten_by_migration() {
        let root =
            std::env::temp_dir().join(format!("xaihi-owned-precedence-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let global = root.join("config/xaihi/owned.txt");
        let legacy = root.join("project/.xaihi/owned.txt");
        fs::create_dir_all(global.parent().unwrap()).unwrap();
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        fs::write(&global, "全局\n").unwrap();
        fs::write(&legacy, "项目\n").unwrap();
        migrate_file(&global, &legacy).unwrap();
        assert_eq!(fs::read_to_string(&global).unwrap(), "全局\n");
        assert_eq!(fs::read_to_string(&legacy).unwrap(), "项目\n");
        let _ = fs::remove_dir_all(root);
    }
}
