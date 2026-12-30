//! Bundle the same fetcher as the offline importer, independent of the working tree.
use crate::Failure;
use std::{
    env,
    ffi::OsString,
    fs,
    fs::OpenOptions,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use xaihi_pack::xaip::View;

#[derive(clap::Args, Default)]
pub(super) struct Options {
    /// Raw AKEData directory (default user cache, XDG_CACHE_HOME/xaihi/ake)
    #[arg(long)]
    cache: Option<PathBuf>,
    /// TableCfg version ID (default manifest.latest)
    #[arg(long)]
    version: Option<String>,
    /// Select additional SkillData and BuffData through an import profile
    #[arg(long)]
    profile: Option<PathBuf>,
    /// Verify the existing cache without network access
    #[arg(long)]
    offline: bool,
}

pub(super) fn run(options: &Options) -> Result<(), Failure> {
    const SOURCE: &str = concat!(
        "RELATION_TOML = r\"\"\"",
        include_str!("../../../tools/ake/relations.toml"),
        "\"\"\"\n",
        include_str!("../../../tools/ake/timeline.py"),
        "\n",
        include_str!("../../../tools/ake/relations.py"),
        "\n",
        include_str!("../../../tools/ake/source.py")
    );
    let cache = match &options.cache {
        Some(path) => path.clone(),
        None => {
            let path = cache();
            migrate_legacy_cache(&path)?;
            path
        }
    };
    let mut args = vec!["--cache".into(), cache.into_os_string()];
    if let Some(version) = &options.version {
        args.extend(["--version".into(), version.into()]);
    }
    if let Some(path) = &options.profile {
        args.extend(["--profile".into(), path.into()]);
    }
    if options.offline {
        args.push("--offline".into());
    }
    let output = worker("refresh", SOURCE, &args)?;
    print!("{}", String::from_utf8_lossy(&output));
    Ok(())
}

pub(super) fn cache() -> PathBuf {
    crate::user_dirs::cache_dir().unwrap_or_else(crate::user_dirs::legacy_cache)
}

pub(super) fn cache_for_read() -> PathBuf {
    let global = cache();
    let legacy = crate::user_dirs::legacy_cache();
    if global.join("roster.json").is_file() || !legacy.join("roster.json").is_file() {
        global
    } else {
        legacy
    }
}

fn migrate_legacy_cache(global: &Path) -> Result<(), Failure> {
    let legacy = crate::user_dirs::legacy_cache();
    migrate_cache(&legacy, global)
}

fn migrate_cache(legacy: &Path, global: &Path) -> Result<(), Failure> {
    if global.join("roster.json").is_file() || !legacy.join("roster.json").is_file() {
        return Ok(());
    }
    copy_cache_tree(legacy, global)
}

fn copy_cache_tree(source: &Path, destination: &Path) -> Result<(), Failure> {
    let entries = fs::read_dir(source).map_err(|error| {
        Failure::input(format!(
            "无法读取旧图鉴缓存 {}（{error}）",
            source.display()
        ))
    })?;
    fs::create_dir_all(destination).map_err(|error| {
        Failure::input(format!(
            "无法创建全局图鉴目录 {}（{error}）",
            destination.display()
        ))
    })?;
    let mut entries = entries
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| Failure::input(format!("无法读取旧图鉴缓存（{error}）")))?;
    entries.sort_by_key(|entry| entry.file_name().to_string_lossy() == "roster.json");
    for entry in entries {
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let file_type = entry
            .file_type()
            .map_err(|error| Failure::input(format!("无法读取旧图鉴缓存条目（{error}）")))?;
        if file_type.is_symlink() {
            return Err(Failure::input(format!(
                "旧图鉴缓存含符号链接，未迁移 {}",
                from.display()
            )));
        }
        if file_type.is_dir() {
            copy_cache_tree(&from, &to)?;
        } else if file_type.is_file() {
            copy_file_if_missing(&from, &to)?;
        }
    }
    Ok(())
}

fn copy_file_if_missing(source: &Path, destination: &Path) -> Result<(), Failure> {
    if destination.exists() {
        return Ok(());
    }
    let name = destination
        .file_name()
        .ok_or_else(|| Failure::input("图鉴缓存中的文件名为空"))?;
    let temporary = destination.with_file_name(format!(
        ".{}.{}.migrate",
        name.to_string_lossy(),
        std::process::id()
    ));
    let result = (|| -> std::io::Result<()> {
        let mut input = fs::File::open(source)?;
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        io::copy(&mut input, &mut output)?;
        output.sync_all()?;
        let linked = fs::hard_link(&temporary, destination);
        let _ = fs::remove_file(&temporary);
        match linked {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(error),
        }
    })();
    result.map_err(|error| {
        let _ = fs::remove_file(&temporary);
        Failure::input(format!("无法迁移图鉴文件 {}（{error}）", source.display()))
    })
}

pub(super) fn init(offline: bool, bundle: Option<&Path>) -> Result<(), Failure> {
    if bundle.is_some() {
        return Err(Failure::input(
            "init prepares the user cache; use data roster directly with --bundle",
        ));
    }
    let cache = cache();
    if !cache.join("roster.json").is_file() {
        migrate_legacy_cache(&cache)?;
    }
    if !cache
        .join("roster.json")
        .try_exists()
        .map_err(|e| Failure::input(format!("无法读取本地图鉴目录（{e}）")))?
    {
        if !offline {
            eprintln!("正在从 data.akedata.wiki 下载并校验图鉴，首次约 57 MiB…");
        }
        run(&Options {
            offline,
            ..Default::default()
        })?;
    }
    let roster = crate::roster::read(None, Some(&cache), View::Sheet)?;
    if roster.cards.is_empty() || roster.gear.is_empty() {
        return Err(Failure::input("图鉴不完整。请用 data refresh 重建。"));
    }
    crate::roster::migrate_legacy_inventory()?;
    println!(
        "图鉴已就绪 · {} · {} 条干员记录 · {} 件装备",
        roster.version,
        roster.cards.len(),
        roster.gear.len()
    );
    println!("共享图鉴保存在 {}", cache.display());
    if let Some(path) = crate::user_dirs::owned_file() {
        println!("共享持有名单保存在 {}", path.display());
    }
    println!("现在可在任意项目打开 Agent，告诉它你有哪些干员。更新图鉴时再用 data refresh。");
    Ok(())
}

fn io_error(err: io::Error) -> Failure {
    Failure::input(format!(
        "本地数据工具启动失败，请保留发行包的 libexec 目录或安装 Python 3.11+（{err}）"
    ))
}

/// Portable builds ship the same two Python entry points next to the executable.
/// Source builds pipe the embedded script to avoid the Windows command-line limit.
pub(super) fn worker(task: &str, script: &str, args: &[OsString]) -> Result<Vec<u8>, Failure> {
    let helper = env::current_exe()
        .map_err(io_error)?
        .with_file_name("libexec")
        .join(format!("xaihi-data{}", env::consts::EXE_SUFFIX));
    let bundled = helper.is_file();
    let mut cmd = if bundled {
        let mut cmd = Command::new(helper);
        cmd.arg(task);
        cmd
    } else {
        let mut cmd = Command::new(if cfg!(windows) { "python" } else { "python3" });
        cmd.args(["-I", "-X", "utf8", "-"]).stdin(Stdio::piped());
        cmd
    };
    let mut child = cmd
        .args(args)
        .env_remove("XAIHI_DEFAULT_PROFILE")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(io_error)?;
    let write = child
        .stdin
        .take()
        .map(|mut input| input.write_all(script.as_bytes()));
    let out = child.wait_with_output().map_err(io_error)?;
    if !out.status.success() {
        return Err(Failure::input(String::from_utf8_lossy(&out.stderr).trim()));
    }
    write.transpose().map_err(io_error)?;
    Ok(out.stdout)
}

#[cfg(test)]
mod tests {
    use super::migrate_cache;
    use std::fs;

    #[test]
    fn legacy_cache_is_copied_and_preserved() {
        let root =
            std::env::temp_dir().join(format!("xaihi-cache-migration-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let legacy = root.join("project/.xaihi/ake");
        let global = root.join("cache/xaihi/ake");
        fs::create_dir_all(legacy.join("public")).unwrap();
        fs::write(legacy.join("roster.json"), "roster").unwrap();
        fs::write(legacy.join("manifest.json"), "manifest").unwrap();
        fs::write(legacy.join("public/table.json"), "table").unwrap();
        migrate_cache(&legacy, &global).unwrap();
        assert_eq!(
            fs::read_to_string(global.join("roster.json")).unwrap(),
            "roster"
        );
        assert_eq!(
            fs::read_to_string(global.join("public/table.json")).unwrap(),
            "table"
        );
        assert!(legacy.join("roster.json").is_file());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn populated_global_cache_takes_precedence_and_stays_unchanged() {
        let root =
            std::env::temp_dir().join(format!("xaihi-cache-precedence-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let legacy = root.join("project/.xaihi/ake");
        let global = root.join("cache/xaihi/ake");
        fs::create_dir_all(&legacy).unwrap();
        fs::create_dir_all(&global).unwrap();
        fs::write(legacy.join("roster.json"), "project").unwrap();
        fs::write(global.join("roster.json"), "global").unwrap();
        migrate_cache(&legacy, &global).unwrap();
        assert_eq!(
            fs::read_to_string(global.join("roster.json")).unwrap(),
            "global"
        );
        assert_eq!(
            fs::read_to_string(legacy.join("roster.json")).unwrap(),
            "project"
        );
        let _ = fs::remove_dir_all(root);
    }
}
