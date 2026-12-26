use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::Path;

use xaihi_lab::{
    ActionCode, CommandTrigger, EnemyId, Frame, OperatorId, Program, SLOT_COUNT, SimCommand,
    SimCommandKind, SlotConfig, SlotId,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AxisError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl AxisError {
    fn new(line: usize, col: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            col,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct AxisSlot {
    pub operator: String,
    pub gears: Vec<String>,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub struct EnergyInit {
    pub value: i64,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub struct MainRef {
    pub slot: SlotId,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub struct AxisCommand {
    pub explicit: bool,
    pub id: String,
    pub kind: SimCommandKind,
    pub trigger: CommandTrigger,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub struct AxisDoc {
    pub pack_id: String,
    pub end: Frame,
    pub initial_sp: i64,
    pub initial_energy: [Option<EnergyInit>; SLOT_COUNT],
    pub main: Option<MainRef>,
    pub slots: [Option<AxisSlot>; SLOT_COUNT],
    pub enemy_label: String,
    pub enemy_id: String,
    pub enemy_line: usize,
    pub enemy_col: usize,
    pub commands: Vec<AxisCommand>,
}

#[derive(Clone, Debug)]
pub struct ResolvedAxis {
    pub explicit_ids: bool,
    pub slots: [SlotConfig; SLOT_COUNT],
    pub main: SlotId,
    pub enemy: EnemyId,
    pub enemy_label: String,
    pub initial_sp: i64,
    pub commands: Vec<SimCommand>,
    pub end_frame: Frame,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AxisIssue {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    col: usize,
}

#[derive(Clone)]
struct RawCommand<'a> {
    id: Option<&'a str>,
    kind: SimCommandKind,
    trigger: CommandTrigger,
    line: usize,
    col: usize,
}

pub fn read_and_parse_axis(path: &Path) -> Result<AxisDoc, AxisReadError> {
    let text = fs::read_to_string(path).map_err(|error| {
        AxisReadError::Io(format!("cannot read axis file {}: {error}", path.display()))
    })?;
    parse_axis(&text).map_err(AxisReadError::Parse)
}

#[derive(Clone, Debug)]
pub enum AxisReadError {
    Io(String),
    Parse(AxisError),
}

pub fn parse_axis(text: &str) -> Result<AxisDoc, AxisError> {
    let mut version_seen = false;
    let mut pack_id: Option<String> = None;
    let mut end: Option<Frame> = None;
    let mut main: Option<MainRef> = None;
    let mut slots: [Option<AxisSlot>; SLOT_COUNT] = std::array::from_fn(|_| None);
    let mut initial_sp = 0i64;
    let mut initial_sp_set = false;
    let mut initial_energy: [Option<EnergyInit>; SLOT_COUNT] = std::array::from_fn(|_| None);
    let mut enemy: Option<(String, String, usize, usize)> = None;
    let mut raw_commands = Vec::new();
    let mut tokens = Vec::new();

    for (line_index, raw_line) in text.lines().enumerate() {
        let line_number = line_index + 1;
        let line = strip_comment(raw_line);
        tokenize(line, &mut tokens);
        let Some(first) = tokens.first() else {
            continue;
        };
        let directive = first.text;
        match directive {
            "xaihi" => {
                if version_seen {
                    return Err(AxisError::new(
                        line_number,
                        first.col,
                        "duplicate 'xaihi' directive",
                    ));
                }
                require_len(&tokens, 2, line_number, directive)?;
                let version = parse_token_u32(&tokens[1], "xaihi version", line_number)?;
                if version != 1 {
                    return Err(AxisError::new(
                        line_number,
                        tokens[1].col,
                        format!("unsupported axis version {version} (expected 1)"),
                    ));
                }
                version_seen = true;
            }
            "pack" => {
                if pack_id.is_some() {
                    return Err(AxisError::new(
                        line_number,
                        first.col,
                        "duplicate 'pack' directive",
                    ));
                }
                require_len(&tokens, 2, line_number, directive)?;
                if tokens[1].text.is_empty() {
                    return Err(AxisError::new(
                        line_number,
                        tokens[1].col,
                        "pack id is empty",
                    ));
                }
                pack_id = Some(tokens[1].text.to_string());
            }
            "end" => {
                if end.is_some() {
                    return Err(AxisError::new(
                        line_number,
                        first.col,
                        "duplicate 'end' directive",
                    ));
                }
                require_len(&tokens, 2, line_number, directive)?;
                let value = parse_token_u32(&tokens[1], "end frame", line_number)?;
                if value == 0 {
                    return Err(AxisError::new(
                        line_number,
                        tokens[1].col,
                        "end frame must be greater than zero",
                    ));
                }
                end = Some(Frame(value));
            }
            "init" => {
                if tokens.len() < 2 {
                    return Err(AxisError::new(
                        line_number,
                        first.col,
                        "'init' requires at least one key=value",
                    ));
                }
                for token in &tokens[1..] {
                    let Some((key, value)) = token.text.split_once('=') else {
                        return Err(AxisError::new(
                            line_number,
                            token.col,
                            "expected key=value in 'init'",
                        ));
                    };
                    if key == "sp" {
                        if initial_sp_set {
                            return Err(AxisError::new(
                                line_number,
                                token.col,
                                "duplicate initial sp",
                            ));
                        }
                        initial_sp =
                            parse_signed_nonnegative(token, value, "initial sp", line_number)?;
                        initial_sp_set = true;
                    } else if let Some((slot_token, suffix)) = key.split_once('.') {
                        if suffix != "energy" {
                            return Err(AxisError::new(
                                line_number,
                                token.col,
                                format!("unknown init key '{key}'"),
                            ));
                        }
                        let Some(slot) = parse_slot(slot_token, line_number, token.col)? else {
                            return Err(AxisError::new(
                                line_number,
                                token.col,
                                format!("invalid slot in init key '{key}'"),
                            ));
                        };
                        let slot_index = slot.index().expect("slot is in range");
                        if initial_energy[slot_index].is_some() {
                            return Err(AxisError::new(
                                line_number,
                                token.col,
                                format!("duplicate initial energy for slot {slot}"),
                            ));
                        }
                        let value =
                            parse_signed_nonnegative(token, value, "initial energy", line_number)?;
                        initial_energy[slot_index] = Some(EnergyInit {
                            value,
                            line: line_number,
                            col: token.col,
                        });
                    } else {
                        return Err(AxisError::new(
                            line_number,
                            token.col,
                            format!("unknown init key '{key}'"),
                        ));
                    }
                }
            }
            "main" => {
                if main.is_some() {
                    return Err(AxisError::new(
                        line_number,
                        first.col,
                        "duplicate 'main' directive",
                    ));
                }
                require_len(&tokens, 2, line_number, directive)?;
                let Some(slot) = parse_slot(tokens[1].text, line_number, tokens[1].col)? else {
                    return Err(AxisError::new(
                        line_number,
                        tokens[1].col,
                        "main must be a slot A-D",
                    ));
                };
                main = Some(MainRef {
                    slot,
                    line: line_number,
                    col: tokens[1].col,
                });
            }
            "slot" => {
                if tokens.len() < 3 {
                    return Err(AxisError::new(
                        line_number,
                        first.col,
                        "'slot' requires a slot name and an operator id",
                    ));
                }
                let Some(slot) = parse_slot(tokens[1].text, line_number, tokens[1].col)? else {
                    return Err(AxisError::new(
                        line_number,
                        tokens[1].col,
                        "slot name must be A-D",
                    ));
                };
                let slot_index = slot.index().expect("slot is in range");
                if slots[slot_index].is_some() {
                    return Err(AxisError::new(
                        line_number,
                        tokens[1].col,
                        format!("slot {slot} is defined more than once"),
                    ));
                }
                let operator = tokens[2].text.to_string();
                if operator.is_empty() {
                    return Err(AxisError::new(
                        line_number,
                        tokens[2].col,
                        "operator id is empty",
                    ));
                }
                let mut level_seen = false;
                let mut gears = Vec::new();
                for token in &tokens[3..] {
                    let Some((key, value)) = token.text.split_once('=') else {
                        return Err(AxisError::new(
                            line_number,
                            token.col,
                            "expected key=value on 'slot'",
                        ));
                    };
                    match key {
                        "level" => {
                            if level_seen {
                                return Err(AxisError::new(
                                    line_number,
                                    token.col,
                                    "duplicate slot level",
                                ));
                            }
                            let _ = parse_signed_u32(token, value, "slot level", line_number)?;
                            level_seen = true;
                        }
                        "gear" => {
                            if value.is_empty() {
                                return Err(AxisError::new(
                                    line_number,
                                    token.col,
                                    "gear id is empty",
                                ));
                            }
                            for gear in value.split(',') {
                                if gear.is_empty() {
                                    return Err(AxisError::new(
                                        line_number,
                                        token.col,
                                        "gear list contains an empty id",
                                    ));
                                }
                                gears.push(gear.to_string());
                            }
                        }
                        _ => {
                            return Err(AxisError::new(
                                line_number,
                                token.col,
                                format!("unknown slot option '{key}'"),
                            ));
                        }
                    }
                }
                slots[slot_index] = Some(AxisSlot {
                    operator,
                    gears,
                    line: line_number,
                    col: tokens[1].col,
                });
            }
            "enemy" => {
                if enemy.is_some() {
                    return Err(AxisError::new(
                        line_number,
                        first.col,
                        "duplicate 'enemy' directive (v1 supports one enemy)",
                    ));
                }
                if tokens.len() < 3 {
                    return Err(AxisError::new(
                        line_number,
                        first.col,
                        "'enemy' requires a label and an enemy id",
                    ));
                }
                let label = tokens[1].text.to_string();
                let enemy_id = tokens[2].text.to_string();
                let mut level_seen = false;
                for token in &tokens[3..] {
                    let Some((key, value)) = token.text.split_once('=') else {
                        return Err(AxisError::new(
                            line_number,
                            token.col,
                            "expected key=value on 'enemy'",
                        ));
                    };
                    match key {
                        "level" => {
                            if level_seen {
                                return Err(AxisError::new(
                                    line_number,
                                    token.col,
                                    "duplicate enemy level",
                                ));
                            }
                            let _ = parse_signed_u32(token, value, "enemy level", line_number)?;
                            level_seen = true;
                        }
                        _ => {
                            return Err(AxisError::new(
                                line_number,
                                token.col,
                                format!("unknown enemy option '{key}'"),
                            ));
                        }
                    }
                }
                enemy = Some((label, enemy_id, line_number, first.col));
            }
            _ => {
                let command = parse_command(&tokens, line_number)?;
                raw_commands.push(command);
            }
        }
    }

    if !version_seen {
        return Err(AxisError::new(0, 1, "missing 'xaihi 1' directive"));
    }
    let Some(pack_id) = pack_id else {
        return Err(AxisError::new(0, 1, "missing 'pack' directive"));
    };
    let Some(end) = end else {
        return Err(AxisError::new(0, 1, "missing 'end' directive"));
    };
    if slots.iter().all(Option::is_none) {
        return Err(AxisError::new(0, 1, "no slots defined"));
    }
    let Some((enemy_label, enemy_id, enemy_line, enemy_col)) = enemy else {
        return Err(AxisError::new(0, 1, "missing 'enemy' directive"));
    };

    let mut explicit_ids = HashSet::new();
    for command in &raw_commands {
        if let Some(id) = command.id {
            if !explicit_ids.insert(id) {
                return Err(AxisError::new(
                    command.line,
                    command.col,
                    format!("duplicate command id '{id}'"),
                ));
            }
        }
    }
    // Generated IDs increase monotonically. Only explicit IDs can collide.
    let mut auto_index = 1usize;
    let mut commands = Vec::with_capacity(raw_commands.len());
    for command in raw_commands {
        let id = match command.id {
            Some(id) => id.to_owned(),
            None => loop {
                let candidate = format!("c{auto_index}");
                auto_index += 1;
                if !explicit_ids.contains(candidate.as_str()) {
                    break candidate;
                }
            },
        };
        commands.push(AxisCommand {
            explicit: command.id.is_some(),
            id,
            kind: command.kind,
            trigger: command.trigger,
            line: command.line,
            col: command.col,
        });
    }

    Ok(AxisDoc {
        pack_id,
        end,
        initial_sp,
        initial_energy,
        main,
        slots,
        enemy_label,
        enemy_id,
        enemy_line,
        enemy_col,
        commands,
    })
}

fn parse_command<'a>(
    tokens: &[Token<'a>],
    line_number: usize,
) -> Result<RawCommand<'a>, AxisError> {
    let first = tokens[0];
    if tokens.len() < 2 {
        return Err(AxisError::new(
            line_number,
            first.col,
            format!("command '{}' requires a slot", first.text),
        ));
    }
    let (kind, option_start) = if first.text == "X" {
        let Some(target) = parse_slot(tokens[1].text, line_number, tokens[1].col)? else {
            return Err(AxisError::new(
                line_number,
                tokens[1].col,
                "X target must be a slot A-D",
            ));
        };
        (SimCommandKind::Switch { target }, 2)
    } else {
        let Some(action) = ActionCode::from_code(first.text) else {
            return Err(AxisError::new(
                line_number,
                first.col,
                format!("unknown directive or action code '{}'", first.text),
            ));
        };
        let Some(slot) = parse_slot(tokens[1].text, line_number, tokens[1].col)? else {
            return Err(AxisError::new(
                line_number,
                tokens[1].col,
                format!("action {} requires a slot A-D", action.as_str()),
            ));
        };
        (SimCommandKind::Action { slot, action }, 2)
    };

    let mut trigger = None;
    let mut id = None;
    for token in &tokens[option_start..] {
        let Some((key, value)) = token.text.split_once('=') else {
            return Err(AxisError::new(
                line_number,
                token.col,
                "expected key=value on command",
            ));
        };
        match key {
            "at" => {
                if trigger.is_some() {
                    return Err(AxisError::new(
                        line_number,
                        token.col,
                        "command has more than one trigger",
                    ));
                }
                let frame = parse_signed_u32(token, value, "at frame", line_number)?;
                trigger = Some(CommandTrigger::At(Frame(frame)));
            }
            "when" => {
                if trigger.is_some() {
                    return Err(AxisError::new(
                        line_number,
                        token.col,
                        "command has more than one trigger",
                    ));
                }
                if value != "ready" {
                    return Err(AxisError::new(
                        line_number,
                        token.col,
                        "only 'when=ready' is supported",
                    ));
                }
                trigger = Some(CommandTrigger::WhenReady);
            }
            "id" => {
                if id.is_some() {
                    return Err(AxisError::new(
                        line_number,
                        token.col,
                        "duplicate command id option",
                    ));
                }
                if value.is_empty() {
                    return Err(AxisError::new(
                        line_number,
                        token.col,
                        "command id is empty",
                    ));
                }
                id = Some(value);
            }
            _ => {
                return Err(AxisError::new(
                    line_number,
                    token.col,
                    format!("unknown command option '{key}'"),
                ));
            }
        }
    }
    let Some(trigger) = trigger else {
        return Err(AxisError::new(
            line_number,
            first.col,
            "command requires 'at=<frame>' or 'when=ready'",
        ));
    };

    Ok(RawCommand {
        id,
        kind,
        trigger,
        line: line_number,
        col: first.col,
    })
}

fn parse_slot(text: &str, line_number: usize, col: usize) -> Result<Option<SlotId>, AxisError> {
    if text.len() == 1 {
        if let Some(slot) = SlotId::from_letter(text.chars().next().unwrap_or('\0')) {
            return Ok(Some(slot));
        }
    }
    if text.is_empty() {
        return Err(AxisError::new(line_number, col, "slot name is empty"));
    }
    Ok(None)
}

fn parse_token_u32(token: &Token<'_>, what: &str, line_number: usize) -> Result<u32, AxisError> {
    token.text.parse::<u32>().map_err(|_| {
        AxisError::new(
            line_number,
            token.col,
            format!("invalid {what} '{}'", token.text),
        )
    })
}

fn parse_signed_u32(
    token: &Token<'_>,
    value: &str,
    what: &str,
    line_number: usize,
) -> Result<u32, AxisError> {
    value
        .parse::<u32>()
        .map_err(|_| AxisError::new(line_number, token.col, format!("invalid {what} '{value}'")))
}

fn parse_signed_nonnegative(
    token: &Token<'_>,
    value: &str,
    what: &str,
    line_number: usize,
) -> Result<i64, AxisError> {
    let parsed = value
        .parse::<i64>()
        .map_err(|_| AxisError::new(line_number, token.col, format!("invalid {what} '{value}'")))?;
    if parsed < 0 {
        return Err(AxisError::new(
            line_number,
            token.col,
            format!("{what} must be non-negative"),
        ));
    }
    Ok(parsed)
}

fn require_len(
    tokens: &[Token<'_>],
    expected: usize,
    line_number: usize,
    directive: &str,
) -> Result<(), AxisError> {
    if tokens.len() != expected {
        return Err(AxisError::new(
            line_number,
            tokens[0].col,
            format!(
                "'{directive}' expects exactly {} token{}",
                expected - 1,
                if expected - 1 == 1 { "" } else { "s" }
            ),
        ));
    }
    Ok(())
}

fn strip_comment(line: &str) -> &str {
    match line.find('#') {
        Some(index) => &line[..index],
        None => line,
    }
}

fn tokenize<'a>(line: &'a str, tokens: &mut Vec<Token<'a>>) {
    tokens.clear();
    let mut start = None;
    for (index, character) in line.char_indices() {
        if character.is_whitespace() {
            if let Some(start_index) = start.take() {
                tokens.push(Token {
                    text: &line[start_index..index],
                    col: start_index + 1,
                });
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(start_index) = start {
        tokens.push(Token {
            text: &line[start_index..],
            col: start_index + 1,
        });
    }
}

mod resolve;
pub use resolve::resolve_axis;
pub fn format_axis_error(path: &Path, error: &AxisError) -> String {
    if error.line == 0 {
        format!("{}: error: {}", path.display(), error.message)
    } else {
        format!(
            "{}:{}:{}: {}",
            path.display(),
            error.line,
            error.col,
            error.message
        )
    }
}

pub fn format_issue(path: &Path, issue: &AxisIssue) -> String {
    if issue.line == 0 {
        format!("{}: error: {}", path.display(), issue.message)
    } else {
        format!(
            "{}:{}:{}: {}",
            path.display(),
            issue.line,
            issue.col,
            issue.message
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_command_ids_skip_explicit_ids() {
        let text = "\
xaihi 1
pack p
end 10
main A
slot A alpha
enemy E1 dummy
M A at=0 id=c2
C A at=1
E A at=2 id=my
C A at=3
M A at=4 id=c3
";
        let doc = parse_axis(text).expect("axis should parse");
        let ids: Vec<&str> = doc
            .commands
            .iter()
            .map(|command| command.id.as_str())
            .collect();
        assert_eq!(ids, ["c2", "c1", "my", "c4", "c3"]);
        assert!(!doc.commands[3].explicit);
        assert!(doc.commands[4].explicit);
    }

    #[test]
    fn duplicate_explicit_command_ids_report_their_line() {
        let text = "\
xaihi 1
pack p
end 10
main A
slot A alpha
enemy E1 dummy
M A at=0 id=dup
C A at=1 id=dup
";
        let error = parse_axis(text).expect_err("duplicate explicit ids must fail");
        assert_eq!(error.line, 8);
        assert_eq!(error.col, 1);
        assert!(error.message.contains("duplicate command id 'dup'"));
    }
}
