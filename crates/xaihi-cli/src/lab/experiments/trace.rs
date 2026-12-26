//! Compare a complete ordered hit trace, without treating agreement as proof of fidelity.
use super::*;
use std::fs;

pub(crate) fn verify(input: &SimInput<'_>, result: &SimResult, path: &Path) -> Result<(), Failure> {
    let text =
        fs::read_to_string(path).map_err(|e| Failure::input(format!("{}: {e}", path.display())))?;
    let mut hits = result.events.iter().filter_map(|e| {
        if let EventKind::Hit {
            command, damage, ..
        } = e.kind
        {
            Some((e.frame.0, &result.commands[command.0].id, damage))
        } else {
            None
        }
    });
    let mut count = 0;
    let mut header = false;
    for (i, line) in text.lines().enumerate() {
        let row = line.split('#').next().unwrap_or_default().trim();
        if row.is_empty() {
            continue;
        }
        let error =
            |message: &str| Failure::input(format!("{}:{} {message}", path.display(), i + 1));
        if !header {
            let expected = format!(
                "pack {} fps {} expected",
                input.program.pack_id, input.program.fps
            );
            if row != expected {
                return Err(error(&format!("expected header '{expected}'")));
            }
            header = true;
            continue;
        }
        let fields = row.split_whitespace().collect::<Vec<_>>();
        let [frame, cmd, value, tolerance] = fields.as_slice() else {
            return Err(error("expected FRAME ID DAMAGE ABS_TOLERANCE"));
        };
        let frame = frame.parse::<u32>().map_err(|_| error("invalid frame"))?;
        let number = |s: &str| {
            s.parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.)
                .ok_or_else(|| error("expected finite nonnegative value"))
        };
        let (reference, tol) = (number(value)?, number(tolerance)?);
        let Some((f, id, damage)) = hits.next() else {
            return Err(error("missing simulated hit"));
        };
        count += 1;
        if id != cmd || f != frame {
            return Err(error(&format!(
                "hit #{count} order/timing: observed {cmd}@{frame}, simulated {id}@{f}"
            )));
        }
        if (damage - reference).abs() > tol {
            return Err(error(&format!(
                "hit #{count} {id}@{f} damage: observed {reference}, simulated {damage}, tolerance {tol}"
            )));
        }
    }
    if count == 0 {
        return Err(Failure::input("empty hit trace"));
    }
    if let Some((frame, id, _)) = hits.next() {
        return Err(Failure::input(format!("extra simulated hit {id}@{frame}")));
    }
    println!(
        "matched {count} ordered hits; supplied reference only, expected mode, simplified damage"
    );
    Ok(())
}
