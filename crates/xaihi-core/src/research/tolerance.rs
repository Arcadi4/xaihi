//! Empirical input tolerance. The caller supplies observations from any simulator.
//! A passing baseline is required. Each probe changes one input in isolation.

#[derive(Debug, PartialEq)]
pub struct Window<T> {
    /// Inclusive offsets relative to the baseline, including disconnected islands.
    pub passing: Vec<(i32, i32)>,
    pub early: i32,
    pub late: i32,
    pub first_early_failure: Option<T>,
    pub first_late_failure: Option<T>,
}

/// Probe every frame in both directions. Only consecutive successes from zero
/// contribute to the margins. A bound with no failure is censored by the scan.
pub fn measure<T, E>(
    radius: u16,
    mut probe: impl FnMut(i32) -> Result<Option<T>, E>,
) -> Result<Window<T>, E> {
    let radius = i32::from(radius);
    let mut passing: Vec<(i32, i32)> = Vec::new();
    let (mut before, mut after) = (None, None);
    for offset in -radius..=radius {
        if offset != 0
            && let Some(failure) = probe(offset)?
        {
            if offset < 0 {
                before = Some(failure);
            } else if after.is_none() {
                after = Some(failure);
            }
            continue;
        }
        match passing.last_mut() {
            Some((_, end)) if *end + 1 == offset => *end = offset,
            _ => passing.push((offset, offset)),
        }
    }
    let &(start, end) = passing
        .iter()
        .find(|&&(a, b)| a <= 0 && b >= 0)
        .expect("zero is the baseline");
    Ok(Window {
        passing,
        early: -start,
        late: end,
        first_early_failure: before,
        first_late_failure: after,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn farther_passes_do_not_bridge_holes() {
        let w = measure(5, |d| {
            assert_ne!(d, 0);
            Ok::<_, ()>([-4, -2, 3, 4].contains(&d).then_some(d))
        })
        .unwrap();
        assert_eq!(w.passing, [(-5, -5), (-3, -3), (-1, 2), (5, 5)]);
        assert_eq!((w.early, w.late), (1, 2));
        assert_eq!(
            (w.first_early_failure, w.first_late_failure),
            (Some(-2), Some(3))
        );
    }
}
