//! Bundle the same fetcher as the offline importer, independent of the working tree.
use crate::Failure;
use std::{path::PathBuf, process::Command};

#[derive(clap::Args)]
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
    let mut cmd = Command::new("python3");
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
    cmd.args(["-I", "-c", SOURCE]);
    if let Some(path) = &options.cache {
        cmd.arg("--cache").arg(path);
    }
    if let Some(version) = &options.version {
        cmd.arg("--version").arg(version);
    }
    if let Some(path) = &options.profile {
        cmd.arg("--profile").arg(path);
    }
    if options.offline {
        cmd.arg("--offline");
    }
    cmd.env_remove("XAIHI_DEFAULT_PROFILE");
    let status = cmd
        .status()
        .map_err(|e| Failure::input(format!("refresh requires Python 3.11+: {e}")))?;
    if !status.success() {
        return Err(Failure::input("AKEData cache refresh failed"));
    }
    Ok(())
}
