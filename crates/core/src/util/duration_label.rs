const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;

/// A call's length as a clock reads it: `0:42`, `12:05`, `1:02:03`.
#[must_use]
pub fn clock_label(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / HOUR, seconds % HOUR / MINUTE, seconds % MINUTE);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A call's length in words: `42 sec`, `3 min`, `1 hr 5 min`.
#[must_use]
pub fn spoken_label(seconds: u64) -> String {
    let (hours, minutes) = (seconds / HOUR, seconds % HOUR / MINUTE);
    match (hours, minutes) {
        (0, 0) => format!("{seconds} sec"),
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} hr"),
        (hours, minutes) => format!("{hours} hr {minutes} min"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_grow_an_hour_field_only_when_needed() {
        assert_eq!(clock_label(42), "0:42");
        assert_eq!(clock_label(725), "12:05");
        assert_eq!(clock_label(3_723), "1:02:03");
    }

    #[test]
    fn spoken_lengths_round_down_to_minutes() {
        assert_eq!(spoken_label(42), "42 sec");
        assert_eq!(spoken_label(185), "3 min");
        assert_eq!(spoken_label(3_900), "1 hr 5 min");
        assert_eq!(spoken_label(7_200), "2 hr");
    }
}
