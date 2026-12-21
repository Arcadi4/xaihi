//! Offline team selection, independent of simulation packs.
use crate::Failure;
use std::{path::PathBuf, process::Command};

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
    /// Omit normal attacks and raw profession/weapon codes
    #[arg(long)]
    compact: bool,
}

pub(super) fn run(options: &Options) -> Result<(), Failure> {
    let mut cmd = Command::new("python3");
    cmd.args(["-I", "-c", include_str!("../../../tools/ake/roster.py")]);
    if let Some(path) = &options.cache {
        cmd.arg("--cache").arg(path);
    }
    for stars in &options.rarity {
        cmd.arg("--rarity").arg(stars.to_string());
    }
    for name in &options.include {
        cmd.arg(format!("--include={}", name.trim()));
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
