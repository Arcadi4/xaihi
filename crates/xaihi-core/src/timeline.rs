//! Absolute, non-repeating intervals. Action segments and hits retain timeline time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start: u32,
    pub end: u32,
    pub lock_inputs: bool,
    pub cooldown_percent: u32,
    pub window_percent: u32,
}

pub fn validate(intervals: &[Interval]) -> Result<(), String> {
    let mut end = 0;
    for i in intervals {
        if i.start < end || i.end <= i.start {
            return Err("timeline intervals must be ordered, nonempty and disjoint".into());
        }
        end = i.end;
    }
    Ok(())
}

// Accumulate hundredths across boundaries, rounding only the final deadline.
pub fn deadline(
    intervals: &[Interval],
    start: u32,
    duration: u32,
    rate: fn(&Interval) -> u32,
) -> Option<u32> {
    let mut left = u64::from(duration) * 100;
    let mut cursor = start;
    for i in &intervals[intervals.partition_point(|i| i.end <= start)..] {
        let gap = u64::from(i.start.saturating_sub(cursor)) * 100;
        if left <= gap {
            break;
        }
        left -= gap;
        cursor = cursor.max(i.start);
        let speed = u64::from(rate(i));
        let work = u64::from(i.end - cursor) * speed;
        if left <= work {
            return Some(cursor + left.div_ceil(speed) as u32);
        }
        left -= work;
        cursor = i.end;
    }
    cursor.checked_add(left.div_ceil(100) as u32)
}

#[test]
fn split_intervals_preserve_fractional_progress() {
    let interval = |start, end| Interval {
        start,
        end,
        lock_inputs: false,
        cooldown_percent: 50,
        window_percent: 0,
    };
    for spans in [
        vec![interval(2, 6)],
        (2..6).map(|t| interval(t, t + 1)).collect(),
    ] {
        assert_eq!(deadline(&spans, 0, 5, |i| i.cooldown_percent), Some(7));
        assert_eq!(deadline(&spans, 0, 5, |i| i.window_percent), Some(9));
        assert_eq!(deadline(&spans, 0, 2, |i| i.window_percent), Some(2));
        assert_eq!(deadline(&spans, 3, 1, |i| i.cooldown_percent), Some(5));
    }
}
