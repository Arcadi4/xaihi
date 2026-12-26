//! Bundle the same fetcher as the offline importer, independent of the working tree.
use crate::Failure;
use std::{
    env,
    ffi::OsString,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use xaihi_pack::xaip::View;

#[derive(clap::Args, Default)]
pub(super) struct Options {
    /// Raw AKEData directory (default .xaihi/ake)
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
    let mut args = Vec::new();
    if let Some(path) = &options.cache {
        args.extend(["--cache".into(), path.into()]);
    }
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

pub(super) fn cache() -> &'static Path {
    Path::new(".xaihi/ake")
}

pub(super) fn init(offline: bool, bundle: Option<&Path>) -> Result<(), Failure> {
    if bundle.is_some() {
        return Err(Failure::input(
            "init prepares the local cache; use data roster directly with --bundle",
        ));
    }
    if !cache()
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
    let roster = crate::roster::read(None, None, View::Sheet)?;
    if roster.cards.is_empty() || roster.gear.is_empty() {
        return Err(Failure::input("图鉴不完整。请用 data refresh 重建。"));
    }
    println!(
        "图鉴已就绪 · {} · {} 条干员记录 · {} 件装备",
        roster.version,
        roster.cards.len(),
        roster.gear.len()
    );
    println!("在本目录打开 Agent，告诉它你有哪些干员。更新图鉴时再用 data refresh。");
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
