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
    /// Diagnose one input in the selected replay (ROUND:LINE[:SEGMENT], all one-based)
    #[arg(long, value_name = "ROUND:LINE[:SEGMENT]")]
    trace: Option<String>,
    /// Search cycle lengths in frames, e.g. 720..900:30 (start..end:step)
    #[arg(long)]
    periods: Option<String>,
    /// Additional rotation with the same team, equipment, goals and constraints
    #[arg(long)]
    compare: Vec<PathBuf>,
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

pub(crate) fn backend(source: Option<&Path>) -> Option<PathBuf> {
    source
        .map(Path::to_owned)
        .or_else(|| env::var_os("XAIHI_ENDAXIS").map(PathBuf::from))
        .filter(|p| !p.as_os_str().is_empty())
}

pub(crate) fn adapter(exe: &Path) -> Option<PathBuf> {
    [
        exe.parent().unwrap(),
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .as_path(),
    ]
    .into_iter()
    .map(|dir| dir.join("tools/endaxis/run.mjs"))
    .find(|path| path.is_file())
}

pub(crate) fn doctor(source: Option<&Path>, bundle: Option<&Path>) -> Result<(), Failure> {
    let exe = env::current_exe().map_err(|e| Failure::input(e.to_string()))?;
    let data = crate::roster::read(bundle, None, xaihi_pack::xaip::View::Sheet)?;
    let bun = format!("bun{}", env::consts::EXE_SUFFIX);
    let bun_found = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .any(|dir| dir.join(&bun).is_file());
    let root = backend(source);
    let has = |name: &str| root.as_ref().is_some_and(|p| p.join(name).is_file());
    println!(
        "{}",
        serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "catalog": {"version": data.version, "operators": data.cards.len(), "gear": data.gear.len()},
            "replayFiles": {"bun": bun_found, "adapter": adapter(&exe).is_some(),
                "source": has("src/application/simulation/nodeSimulation.ts"),
                "kernel": has("packages/battle-kernel/compiled/battle.wasm")},
            "simulated": false
        })
    );
    Ok(())
}

pub(crate) fn run(o: &Options, bundle: Option<&Path>) -> Result<ExitCode, Failure> {
    let source = backend(o.source.as_deref()).ok_or_else(|| {
        Failure::input("请用 --source 指定可信的本地 Endaxis 目录，或设置 XAIHI_ENDAXIS。仅静态检查可用 xaihi compile")
    })?;
    let exe = env::current_exe().map_err(|e| Failure::input(e.to_string()))?;
    let adapter = adapter(&exe)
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
    if let Some(trace) = &o.trace {
        cmd.arg("--trace").arg(trace);
    }
    if let Some(range) = &o.periods {
        cmd.arg("--periods").arg(range);
    }
    for path in &o.compare {
        cmd.arg("--compare").arg(path);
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
