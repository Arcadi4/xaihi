#[cfg(feature = "lab")]
mod lab;
mod refresh;
mod review;
mod roster;

use clap::{Parser, Subcommand};
use std::{path::PathBuf, process::ExitCode};
use xaihi_pack::xaip::XaipPackSource;

#[derive(Parser)]
#[command(
    name = "xaihi",
    version,
    about = "Offline battle research, team planning and rotation experiments for agents"
)]
struct Cli {
    #[cfg(feature = "lab")]
    /// Directory containing dev TOML packs (default: $XAIHI_PACK_DIR or fixtures/packs)
    #[arg(long, global = true, value_name = "DIR")]
    pack_dir: Option<PathBuf>,

    /// Use a read-only local .xaip catalog
    #[cfg_attr(feature = "lab", arg(conflicts_with = "pack_dir"))]
    #[arg(long, global = true, value_name = "FILE")]
    bundle: Option<PathBuf>,

    #[cfg(feature = "lab")]
    /// Pack id for data commands; optional when the pack directory has one pack
    #[arg(long, global = true, value_name = "ID")]
    pack: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the offline guide for team planning and external battle reports
    Guide,
    /// Check per-round constraints and execution evidence
    Review(review::Options),
    /// Measure single-input margins or check simultaneous offset samples
    Tolerance(review::tolerance::Options),
    /// Query the roster, loadouts and source evidence or refresh the local cache
    Data {
        #[command(subcommand)]
        command: DataCommand,
    },
    #[cfg(feature = "lab")]
    #[command(flatten)]
    Lab(Box<lab::Command>),
}

#[derive(Subcommand)]
enum DataCommand {
    /// Refresh original AKEData JSON files without rewriting packs or axes
    Refresh(refresh::Options),
    /// Select by rarity OR extra names/IDs using local skill descriptions only
    Roster(Box<roster::Options>),
    /// Inspect source evidence only. Key: summary, coverage, skill/ID or buff/ID
    Evidence {
        #[arg(default_value = "summary")]
        key: String,
        /// Preview conditional arms from JSON facts (Source, Owner, counts, values)
        #[arg(long, value_name = "JSON")]
        facts: Option<String>,
    },
    #[cfg(feature = "lab")]
    #[command(flatten)]
    Lab(lab::DataCommand),
}

#[derive(Debug)]
struct Failure {
    message: String,
    code: u8,
}

impl Failure {
    fn input(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: 1,
        }
    }

    #[cfg(feature = "lab")]
    fn internal(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: 2,
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("error: {}", failure.message);
            ExitCode::from(failure.code)
        }
    }
}

fn run(cli: &Cli) -> Result<(), Failure> {
    match &cli.command {
        Command::Guide => {
            print!("{}", include_str!("../../../skills/xaihi/rotation.md"));
            Ok(())
        }
        Command::Review(opts) => review::run(cli, opts),
        Command::Tolerance(opts) => review::tolerance::run(cli, opts),
        Command::Data { command } => run_data(cli, command),
        #[cfg(feature = "lab")]
        Command::Lab(command) => lab::run(cli, command),
    }
}

fn run_data(cli: &Cli, command: &DataCommand) -> Result<(), Failure> {
    match command {
        DataCommand::Roster(options) => roster::run(options, cli.bundle.as_deref()),
        DataCommand::Refresh(options) => {
            if cli.bundle.is_some() {
                return Err(Failure::input(
                    "XAIP is read-only; refresh the cache and rebuild the bundle",
                ));
            }
            refresh::run(options)
        }
        DataCommand::Evidence { key, facts } => {
            let path = cli
                .bundle
                .as_deref()
                .ok_or_else(|| Failure::input("data evidence requires --bundle FILE.xaip. For cached skills or gear use data roster"))?;
            let record = XaipPackSource::open(path)
                .and_then(|source| source.evidence(key))
                .map_err(|error| Failure::input(error.to_string()))?;
            if let Some(input) = facts {
                let preview = xaihi_pack::branches::preview(&record, input)
                    .map_err(|error| Failure::input(error.to_string()))?;
                println!("{preview}");
            } else {
                println!("{record}");
            }
            Ok(())
        }
        #[cfg(feature = "lab")]
        DataCommand::Lab(cmd) => lab::run_data(cli, cmd),
    }
}
