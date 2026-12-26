mod action_facts;
mod analyze;
mod common;
mod data;
mod equip;
mod experiments;
mod explain;
mod inspect;
mod planning;
mod refresh;
mod render;
mod review;
mod roster;
mod xai;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use xaihi_core::{Frame, Program, RandomMode, SimInput, SimResult};
use xaihi_pack::{PackSource, TomlPackSource, xaip::XaipPackSource};

use crate::xai::{
    format_axis_error, format_issue, read_and_parse_axis, resolve_axis, ResolvedAxis,
};

#[derive(Parser)]
#[command(
    name = "xaihi",
    version,
    about = "Offline battle research, team planning and rotation experiments for agents"
)]
struct Cli {
    /// Directory containing dev TOML packs (default: $XAIHI_PACK_DIR or fixtures/packs)
    #[arg(long, global = true, value_name = "DIR")]
    pack_dir: Option<PathBuf>,

    /// Read a self-contained .xaip file instead of a TOML directory
    #[arg(long, global = true, conflicts_with = "pack_dir", value_name = "FILE")]
    bundle: Option<PathBuf>,

    /// Pack id for data commands; optional when the pack directory has one pack
    #[arg(long, global = true, value_name = "ID")]
    pack: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the offline equipment, rotation and simulation guide
    Guide,
    /// Check per-round constraints on a native axis or an external battle report
    Review(review::Options),
    /// Measure frame-by-frame tolerance around fixed inputs without choosing a strategy
    Tolerance(review::tolerance::Options),
    /// Replay candidate teams and loadouts under common constraints
    Evaluate(planning::Evaluation),
    /// Query local packs or refresh the AKEData raw cache
    Data {
        #[command(subcommand)]
        command: DataCommand,
    },
    /// Static equipment and cooldown previews without simulation
    Equip {
        #[command(subcommand)]
        command: EquipCommand,
    },
    /// Compare two axes in the same expected-mode simulation environment
    Diff {
        /// Include individual event differences
        #[arg(long)]
        details: bool,
        #[arg(long)]
        old: PathBuf,
        #[arg(long)]
        new: PathBuf,
    },
    /// Analyze combo windows, trigger chains, resources, and idle time
    Analyze {
        #[command(flatten)]
        options: experiments::Options,
        /// Omit explanatory notes and repeated failure details
        #[arg(long)]
        compact: bool,
        #[arg(long)]
        axis: PathBuf,
    },
    /// Parse and validate an axis file without simulating it
    Validate {
        #[arg(long)]
        axis: PathBuf,
    },
    /// Print static build and action facts for an axis without simulating it
    Inspect {
        #[arg(long)]
        axis: PathBuf,
    },
    /// Run an axis and print the default frame track or a summary
    Simulate {
        #[arg(long)]
        axis: PathBuf,
        /// Print the compact summary instead of the default track
        #[arg(long)]
        summary: bool,
        /// First output frame (inclusive); applies to the default track
        #[arg(long)]
        from: Option<u32>,
        /// Output end frame (exclusive); applies to the default track
        #[arg(long)]
        to: Option<u32>,
        /// Write the text summary report to this file
        #[arg(long, value_name = "FILE")]
        report: Option<PathBuf>,
        /// Random mode; expected is the default
        #[arg(long, value_enum, default_value_t = ModeArg::Expected)]
        mode: ModeArg,
        /// Seed required for seeded mode
        #[arg(long)]
        seed: Option<u64>,
    },
    /// Explain one frame or one command from the shared event log
    Explain {
        #[arg(long)]
        axis: PathBuf,
        #[arg(long, conflicts_with = "command")]
        frame: Option<u32>,
        #[arg(long, conflicts_with = "frame")]
        command: Option<String>,
        #[arg(long, value_enum, default_value_t = ModeArg::Expected)]
        mode: ModeArg,
        #[arg(long)]
        seed: Option<u64>,
    },
}

#[derive(Subcommand)]
enum DataCommand {
    /// Refresh original AKEData JSON files without rewriting packs or axes
    Refresh(refresh::Options),
    /// Select by rarity OR extra names/IDs using local skill descriptions only
    Roster(roster::Options),
    /// Inspect source evidence only. Key: summary, coverage, skill/ID or buff/ID
    Evidence {
        #[arg(default_value = "summary")]
        key: String,
        /// Preview conditional arms from JSON facts (Source, Owner, counts, values)
        #[arg(long, value_name = "JSON")]
        facts: Option<String>,
    },
    /// Discover available local packs
    Packs,
    /// Show potential triggers and gear for a candidate pool
    Pool(planning::Pool),
    /// Find operators, gear, and sets by id or name text
    Find { text: String },
    /// List operators, gear, or sets
    List {
        #[arg(value_enum)]
        kind: DataListKind,
    },
    /// Show a single operator, gear, or set
    Show {
        #[arg(value_enum)]
        kind: DataShowKind,
        id: String,
    },
}

#[derive(Subcommand)]
enum EquipCommand {
    /// Preview gear overrides and effective cooldowns against an existing axis
    Preview {
        #[arg(long)]
        axis: PathBuf,
        /// Replace a slot's gear list, e.g. A=g_cd,other (use A= to clear it)
        #[arg(long = "slot", value_name = "SLOT=GEAR[,GEAR...]")]
        slot: Vec<String>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum DataListKind {
    Operators,
    Gear,
    Sets,
}

impl DataListKind {
    fn as_str(self) -> &'static str {
        match self {
            DataListKind::Operators => "operators",
            DataListKind::Gear => "gear",
            DataListKind::Sets => "sets",
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum DataShowKind {
    Operator,
    Gear,
    Set,
}

impl DataShowKind {
    fn as_str(self) -> &'static str {
        match self {
            DataShowKind::Operator => "operator",
            DataShowKind::Gear => "gear",
            DataShowKind::Set => "set",
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ModeArg {
    Expected,
    Seeded,
}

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
        Command::Evaluate(opts) => planning::evaluate(cli, opts),
        Command::Data { command } => run_data(cli, command),
        Command::Equip { command } => run_equip(cli, command),
        Command::Diff { old, new, details } => experiments::diff(cli, old, new, *details),
        Command::Analyze {
            axis,
            compact,
            options,
        } => run_analyze(cli, axis, *compact, options),
        Command::Validate { axis } => run_validate(cli, axis),
        Command::Inspect { axis } => run_inspect(cli, axis),
        Command::Simulate {
            axis,
            summary,
            from,
            to,
            report,
            mode,
            seed,
        } => run_simulate(
            cli,
            axis,
            *summary,
            *from,
            *to,
            report.as_deref(),
            *mode,
            *seed,
        ),
        Command::Explain {
            axis,
            frame,
            command,
            mode,
            seed,
        } => run_explain(cli, axis, *frame, command.as_deref(), *mode, *seed),
    }
}

fn pack_dir(cli: &Cli) -> PathBuf {
    cli.pack_dir
        .clone()
        .or_else(|| env::var_os("XAIHI_PACK_DIR").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("fixtures/packs"))
}

fn local_source(cli: &Cli) -> Result<Box<dyn PackSource>, Failure> {
    if let Some(path) = &cli.bundle {
        let source = XaipPackSource::open(path).map_err(|e| Failure::input(e.to_string()))?;
        return Ok(Box::new(source));
    }
    Ok(Box::new(TomlPackSource::new(pack_dir(cli))))
}

fn run_data(cli: &Cli, command: &DataCommand) -> Result<(), Failure> {
    if let DataCommand::Evidence { key, facts } = command {
        let path = cli.bundle.as_deref()
            .ok_or_else(|| Failure::input("data evidence requires --bundle FILE.xaip"))?;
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
        return Ok(());
    }
    if let DataCommand::Roster(options) = command {
        return roster::run(options, cli.bundle.as_deref());
    }
    if let DataCommand::Refresh(options) = command {
        if cli.bundle.is_some() {
            return Err(Failure::input("XAIP is read-only; refresh the cache and rebuild the bundle"));
        }
        return refresh::run(options);
    }
    let source = local_source(cli)?;
    if matches!(command, DataCommand::Packs) {
        for id in source
            .available_pack_ids()
            .map_err(|e| Failure::input(e.to_string()))?
        {
            println!("{id}");
        }
        return Ok(());
    }
    let pack_id = match &cli.pack {
        Some(id) => id.clone(),
        None => {
            let ids = source
                .available_pack_ids()
                .map_err(|error| Failure::input(error.to_string()))?;
            match ids.as_slice() {
                [] => {
                    return Err(Failure::input(format!(
                        "no packs found in {}",
                        cli.bundle.clone().unwrap_or_else(|| pack_dir(cli)).display()
                    )))
                }
                [only] => only.clone(),
                _ => {
                    return Err(Failure::input(format!(
                        "multiple packs found in {}; select one with --pack",
                        cli.bundle.clone().unwrap_or_else(|| pack_dir(cli)).display()
                    )))
                }
            }
        }
    };
    let program = source
        .load(&pack_id)
        .map_err(|error| Failure::input(error.to_string()))?;
    let output = match command {
        DataCommand::Packs | DataCommand::Refresh(_) | DataCommand::Roster(_)
        | DataCommand::Evidence { .. } => unreachable!(),
        DataCommand::Pool(pool) => planning::pool(&program, pool)?,
        DataCommand::Find { text } => data::render_find(&program, text),
        DataCommand::List { kind } => {
            data::render_list(&program, kind.as_str()).map_err(Failure::input)?
        }
        DataCommand::Show { kind, id } => {
            data::render_show(&program, kind.as_str(), id).map_err(Failure::input)?
        }
    };
    print!("{output}");
    Ok(())
}

fn read_axis(cli: &Cli, axis_path: &Path) -> Result<xai::AxisDoc, Failure> {
    let doc = read_and_parse_axis(axis_path).map_err(|error| match error {
        xai::AxisReadError::Io(message) => Failure::input(message),
        xai::AxisReadError::Parse(error) => Failure::input(format_axis_error(axis_path, &error)),
    })?;
    if let Some(override_pack) = &cli.pack {
        if override_pack != &doc.pack_id {
            return Err(Failure::input(format!(
                "axis selects pack '{}', but --pack '{}' was given",
                doc.pack_id, override_pack
            )));
        }
    }
    Ok(doc)
}

fn prepare_axis(cli: &Cli, axis_path: &Path) -> Result<(Program, ResolvedAxis), Failure> {
    let doc = read_axis(cli, axis_path)?;
    let program = local_source(cli)?
        .load(&doc.pack_id)
        .map_err(|error| Failure::input(error.to_string()))?;
    let resolved = resolve_in(&doc, &program, axis_path)?;
    Ok((program, resolved))
}

fn resolve_in(
    doc: &xai::AxisDoc,
    program: &Program,
    axis_path: &Path,
) -> Result<ResolvedAxis, Failure> {
    if doc.pack_id != program.pack_id {
        return Err(Failure::input("cannot compare different pack definitions"));
    }
    resolve_axis(doc, program).map_err(|issues| {
        let lines: Vec<String> = issues
            .iter()
            .map(|issue| format_issue(axis_path, issue))
            .collect();
        Failure::input(lines.join("\n"))
    })
}

fn run_validate(cli: &Cli, axis_path: &Path) -> Result<(), Failure> {
    let (program, resolved) = prepare_axis(cli, axis_path)?;
    let occupied = resolved
        .slots
        .iter()
        .filter(|slot| slot.operator.is_some())
        .count();
    println!(
        "valid: pack={} slots={} commands={} end={}",
        program.pack_id,
        occupied,
        resolved.commands.len(),
        resolved.end_frame
    );
    Ok(())
}

fn run_inspect(cli: &Cli, axis_path: &Path) -> Result<(), Failure> {
    let (program, resolved) = prepare_axis(cli, axis_path)?;
    let output = inspect::render_inspect(&program, axis_path, &resolved);
    print!("{output}");
    Ok(())
}

fn run_equip(cli: &Cli, command: &EquipCommand) -> Result<(), Failure> {
    match command {
        EquipCommand::Preview { axis, slot } => {
            let (program, resolved) = prepare_axis(cli, axis)?;
            let overrides =
                equip::parse_overrides(slot, &program, &resolved).map_err(Failure::input)?;
            let after = equip::apply_overrides(&resolved, &overrides);
            let output = equip::render_preview(&program, axis, &resolved, &after, &overrides);
            print!("{output}");
            Ok(())
        }
    }
}

fn run_analyze(
    cli: &Cli,
    axis_path: &Path,
    compact: bool,
    options: &experiments::Options,
) -> Result<(), Failure> {
    let (program, resolved) = prepare_axis(cli, axis_path)?;
    let explicit = resolved.explicit_ids;
    let input = build_input(&program, resolved, RandomMode::Expected);
    if options.limits.active() {
        if options.timing.is_none() && options.cycles.is_none() {
            return Err(Failure::input(
                "evaluation constraints require --cycles or --timing",
            ));
        }
        options.limits.validate(&program, explicit)?;
    }
    if options.timing.is_some() {
        return experiments::timing(&input, options, explicit);
    }
    if let Some(n) = options.cycles {
        return experiments::cycles(input, n, options.repeat_from.as_deref(), &options.limits);
    }
    let result = run_simulation(&input, |_| false)?;
    if let Some(path) = &options.verify_hits {
        return experiments::trace::verify(&input, &result, path);
    }
    if options.effects {
        let focus = options
            .focus
            .as_deref()
            .map(|name| {
                result
                    .commands
                    .iter()
                    .position(|c| c.id == name)
                    .ok_or_else(|| Failure::input(format!("unknown command {name}")))
            })
            .transpose()?;
        print!(
            "{}",
            analyze::effects::render(&input, &result, focus, compact)
        );
        return Ok(());
    }
    let output = analyze::render_analysis(axis_path, &input, &result, compact);
    print!("{output}");
    Ok(())
}

fn random_mode(mode: ModeArg, seed: Option<u64>) -> Result<RandomMode, Failure> {
    match (mode, seed) {
        (ModeArg::Expected, None) => Ok(RandomMode::Expected),
        (ModeArg::Expected, Some(_)) => {
            Err(Failure::input("--seed can only be used with --mode seeded"))
        }
        (ModeArg::Seeded, Some(seed)) => Ok(RandomMode::Seeded(seed)),
        (ModeArg::Seeded, None) => Err(Failure::input(
            "--mode seeded requires an explicit --seed <N>",
        )),
    }
}

fn build_input<'a>(
    program: &'a Program,
    resolved: ResolvedAxis,
    random: RandomMode,
) -> SimInput<'a> {
    SimInput {
        program,
        slots: resolved.slots,
        main: resolved.main,
        enemy: resolved.enemy,
        enemy_label: resolved.enemy_label,
        initial_sp: resolved.initial_sp,
        commands: resolved.commands,
        end_frame: resolved.end_frame,
        random,
    }
}

fn run_simulation(
    input: &SimInput<'_>,
    keep: impl Fn(Frame) -> bool,
) -> Result<SimResult, Failure> {
    xaihi_core::run_with_snapshots(input, keep)
        .map_err(|error| Failure::internal(format!("simulation failed: {error}")))
}

#[allow(clippy::too_many_arguments)]
fn run_simulate(
    cli: &Cli,
    axis_path: &Path,
    summary: bool,
    from: Option<u32>,
    to: Option<u32>,
    report: Option<&Path>,
    mode: ModeArg,
    seed: Option<u64>,
) -> Result<(), Failure> {
    let random = random_mode(mode, seed)?;
    let (program, resolved) = prepare_axis(cli, axis_path)?;
    let end = resolved.end_frame;

    if summary && (from.is_some() || to.is_some()) {
        return Err(Failure::input(
            "--from/--to apply to the default track and cannot be combined with --summary",
        ));
    }
    let from_frame = Frame(from.unwrap_or(0));
    let to_frame = Frame(to.unwrap_or(end.0));
    if from_frame.0 >= to_frame.0 {
        return Err(Failure::input(format!(
            "empty frame range {}..{}; --from must be less than --to",
            from_frame, to_frame
        )));
    }
    if to_frame.0 > end.0 || from_frame.0 > end.0 {
        return Err(Failure::input(format!(
            "output range {}..{} is outside simulated frames 0..{}",
            from_frame, to_frame, end
        )));
    }

    let input = build_input(&program, resolved, random);
    let needs_summary = summary || report.is_some();
    let result = run_simulation(&input, |frame| {
        (!summary && (from_frame..to_frame).contains(&frame))
            || (needs_summary && frame.0 + 1 == end.0)
    })?;
    if needs_summary {
        let text = render::render_summary(&result, &program);
        if let Some(path) = report {
            fs::write(path, &text).map_err(|error| {
                Failure::internal(format!("cannot write report {}: {error}", path.display()))
            })?;
        }
        if summary {
            print!("{text}");
        }
    }
    if !summary {
        let track = render::render_track(&result, &program, from_frame, to_frame);
        print!("{track}");
    }
    Ok(())
}

fn run_explain(
    cli: &Cli,
    axis_path: &Path,
    frame: Option<u32>,
    command: Option<&str>,
    mode: ModeArg,
    seed: Option<u64>,
) -> Result<(), Failure> {
    let random = random_mode(mode, seed)?;
    let (program, resolved) = prepare_axis(cli, axis_path)?;
    let input = build_input(&program, resolved, random);
    let result = run_simulation(&input, |_| false)?;
    let output = match (frame, command) {
        (Some(frame), None) => explain::render_frame_explain(&result, &program, Frame(frame))
            .map_err(Failure::input)?,
        (None, Some(command)) => {
            explain::render_command_explain(&result, &program, command).map_err(Failure::input)?
        }
        (Some(_), Some(_)) => {
            return Err(Failure::input(
                "--frame and --command cannot be used together",
            ))
        }
        (None, None) => {
            return Err(Failure::input(
                "explain requires either --frame <N> or --command <ID>",
            ))
        }
    };
    print!("{output}");
    Ok(())
}
