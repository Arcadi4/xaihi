#[cfg(feature = "lab")]
mod lab;
mod refresh;
mod review;
mod roster;
mod run;
mod user_dirs;

use clap::{CommandFactory, Parser, Subcommand};
use std::{
    io::{self, IsTerminal},
    path::PathBuf,
    process::ExitCode,
};
use xaihi_pack::xaip::XaipPackSource;

#[derive(Parser)]
#[command(
    name = "xaihi",
    version,
    about = "Offline team planning and rotation analysis. Run without arguments for the TUI."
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
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Browse operators, team sheets and rotations interactively
    Tui {
        /// Trusted Endaxis checkout for exporting plans (or XAIHI_ENDAXIS)
        #[arg(long)]
        source: Option<PathBuf>,
    },
    /// Prepare the user-wide catalog once. Reuse an existing index without networking
    Init {
        /// Rebuild a missing index only from cached tables
        #[arg(long)]
        offline: bool,
    },
    /// Inspect local catalog and replay files without running the backend
    Doctor {
        /// Endaxis checkout to inspect (or XAIHI_ENDAXIS)
        #[arg(long)]
        source: Option<PathBuf>,
    },
    /// Advanced rotation experiments and external battle reports
    Guide,
    /// Compile a text rotation into a checked team sheet, without simulating
    Compile(roster::axis::Options),
    /// Resolve equipment and events, replay and verify with trusted local Endaxis
    #[cfg_attr(not(feature = "lab"), command(visible_alias = "analyze"))]
    Run(Box<run::Options>),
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
    /// Local skills and team links. Use --include NAME,NAME directly for a short list
    Roster(Box<roster::Options>),
    /// Compare weapon passives and set conditions by exact item name or ID
    Gear(roster::loadout::Query),
    /// Requires --bundle. Inspect summary, coverage, skill/ID or buff/ID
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
        Ok(status) => status,
        Err(failure) => {
            eprintln!("error: {}", failure.message);
            ExitCode::from(failure.code)
        }
    }
}

fn run(cli: &Cli) -> Result<ExitCode, Failure> {
    if cli.command.is_none() && !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
        Cli::command()
            .print_help()
            .map_err(|e| Failure::input(e.to_string()))?;
        return Ok(ExitCode::SUCCESS);
    }
    match cli
        .command
        .as_ref()
        .unwrap_or(&Command::Tui { source: None })
    {
        Command::Init { offline } => refresh::init(*offline, cli.bundle.as_deref()),
        Command::Doctor { source } => run::doctor(source.as_deref(), cli.bundle.as_deref()),
        Command::Tui { source } => roster::tui::run(cli.bundle.as_deref(), source.as_deref()),
        Command::Guide => {
            print!("{}", include_str!("../../../skills/xaihi/rotation.md"));
            Ok(())
        }
        Command::Compile(opts) => roster::axis::run(opts, cli.bundle.as_deref()),
        Command::Run(opts) => return run::run(opts, cli.bundle.as_deref()),
        Command::Review(opts) => review::run(cli, opts),
        Command::Tolerance(opts) => review::tolerance::run(cli, opts),
        Command::Data { command } => run_data(cli, command),
        #[cfg(feature = "lab")]
        Command::Lab(command) => lab::run(cli, command),
    }?;
    Ok(ExitCode::SUCCESS)
}

fn run_data(cli: &Cli, command: &DataCommand) -> Result<(), Failure> {
    match command {
        DataCommand::Gear(opts) => roster::loadout::query(opts, cli.bundle.as_deref()),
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
