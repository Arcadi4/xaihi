//! Only this command starts the local adapter. No command or path is read from an axis.
use crate::Failure;
use std::{
    env,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

#[derive(clap::Args)]
pub(crate) struct Options {
    /// UTF-8 .axis file
    input: PathBuf,
    /// Trusted Endaxis checkout with a built kernel (or XAIHI_ENDAXIS)
    #[arg(long)]
    source: Option<PathBuf>,
    #[arg(long, conflicts_with = "bundle")]
    cache: Option<PathBuf>,
    /// Check the local operator roster, not equipment inventory
    #[arg(long)]
    owned: bool,
    /// Continuous repetitions, up to 18000 frames in total
    #[arg(long, default_value_t = 1)]
    cycles: u32,
    /// Initial dummy health
    #[arg(long)]
    hp: Option<u64>,
    /// Maximum team loadouts sampled for auto (default 8, at most 128 combined trials)
    #[arg(long)]
    candidates: Option<u32>,
    /// Keep the full receipt including failed attempts
    #[arg(long)]
    report: Option<PathBuf>,
    /// Export the selected single-round Endaxis project
    #[arg(long)]
    project: Option<PathBuf>,
    /// Export a resolved team sheet
    #[arg(long)]
    sheet: Option<PathBuf>,
    /// Save a replayable .axis with fixed equipment and delays on success
    #[arg(long)]
    lock: Option<PathBuf>,
    /// Machine-readable summary instead of the short trace
    #[arg(long)]
    json: bool,
}

pub(crate) fn run(o: &Options, bundle: Option<&Path>) -> Result<ExitCode, Failure> {
    let source = o
        .source
        .clone()
        .or_else(|| env::var_os("XAIHI_ENDAXIS").map(PathBuf::from))
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| {
            Failure::input("请用 --source 指定可信的本地 Endaxis 目录，或设置 XAIHI_ENDAXIS")
        })?;
    let exe = env::current_exe().map_err(|e| Failure::input(e.to_string()))?;
    let adapter = [
        exe.parent().unwrap(),
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .as_path(),
    ]
    .into_iter()
    .map(|dir| dir.join("tools/endaxis/run.mjs"))
    .find(|path| path.is_file())
    .ok_or_else(|| Failure::input("缺少本地适配器，请在可执行文件旁保留 tools/endaxis 目录"))?;
    let mut cmd = Command::new("bun");
    cmd.arg("--no-install")
        .arg(adapter)
        .arg("--cli")
        .arg(&exe)
        .arg("--source")
        .arg(source)
        .arg("--cycles")
        .arg(o.cycles.to_string());
    for (flag, path) in [
        ("--bundle", bundle),
        ("--cache", o.cache.as_deref()),
        ("--report", o.report.as_deref()),
        ("--project", o.project.as_deref()),
        ("--sheet", o.sheet.as_deref()),
        ("--lock", o.lock.as_deref()),
    ] {
        if let Some(path) = path {
            cmd.arg(flag).arg(path);
        }
    }
    if o.owned {
        cmd.arg("--owned");
    }
    if !o.json {
        cmd.arg("--human");
    }
    if let Some(hp) = o.hp {
        cmd.arg("--hp").arg(hp.to_string());
    }
    if let Some(count) = o.candidates {
        cmd.arg("--candidates").arg(count.to_string());
    }
    let status = cmd
        .arg("--")
        .arg(&o.input)
        .status()
        .map_err(|e| Failure::input(format!("无法启动本地 Bun 适配器 {e}")))?;
    Ok(ExitCode::from(match status.code() {
        Some(0) => 0,
        Some(2) => 2,
        _ => 1,
    }))
}
