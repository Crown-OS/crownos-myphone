use chrono::{DateTime, Datelike, FixedOffset, Local, Offset, TimeDelta, Utc};

use crate::model::time::UnixMillis;

const WEEK_DAYS: i64 = 7;

/// "Now" in the user's time zone, taken once so a whole list reads the same
/// day boundaries, and so tests can pin it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalClock {
    pub now: UnixMillis,
    pub utc_offset_s: i32,
}

impl LocalClock {
    #[must_use]
    pub fn now() -> Self {
        let now = Local::now();
        Self {
            now: UnixMillis(u64::try_from(now.timestamp_millis()).unwrap_or_default()),
            utc_offset_s: now.offset().fix().local_minus_utc(),
        }
    }

    fn local(&self, at: UnixMillis) -> Option<DateTime<FixedOffset>> {
        let offset = FixedOffset::east_opt(self.utc_offset_s)?;
        let millis = i64::try_from(at.0).ok()?;
        Some(DateTime::<Utc>::from_timestamp_millis(millis)?.with_timezone(&offset))
    }

    /// "14:05" today, "Yesterday", a weekday within the week, else a date.
    #[must_use]
    pub fn when_label(&self, at: UnixMillis) -> String {
        let (Some(now), Some(then)) = (self.local(self.now), self.local(at)) else {
            return String::new();
        };
        let days = (now.date_naive() - then.date_naive()).num_days();
        match days {
            0 => then.format("%H:%M").to_string(),
            1 => "Yesterday".to_owned(),
            2..WEEK_DAYS => then.format("%A").to_string(),
            _ if then.year() == now.year() => then.format("%-d %b").to_string(),
            _ => then.format("%-d %b %Y").to_string(),
        }
    }

    /// The full date and time, for a detail line: "Tuesday 4 Nov, 14:05".
    #[must_use]
    pub fn full_label(&self, at: UnixMillis) -> String {
        self.local(at)
            .map(|then| then.format("%A %-d %b, %H:%M").to_string())
            .unwrap_or_default()
    }

    /// "just now", "5 min ago", "3 hr ago", or the day it was.
    #[must_use]
    pub fn age_label(&self, at: UnixMillis) -> String {
        let millis = i64::try_from(self.now.0.saturating_sub(at.0)).unwrap_or(i64::MAX);
        let age = TimeDelta::milliseconds(millis);
        match (age.num_minutes(), age.num_hours()) {
            (0, _) => "just now".to_owned(),
            (minutes, 0) => format!("{minutes} min ago"),
            (_, hours) if hours < 24 => format!("{hours} hr ago"),
            _ => self.when_label(at),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wednesday 4 Nov 2026, 12:00 UTC, seen from UTC+1.
    const CLOCK: LocalClock = LocalClock {
        now: UnixMillis(1_793_793_600_000),
        utc_offset_s: 3_600,
    };
    const HOUR: u64 = 3_600_000;
    const DAY: u64 = 24 * HOUR;

    #[test]
    fn labels_shorten_with_recency() {
        assert_eq!(CLOCK.when_label(UnixMillis(CLOCK.now.0 - HOUR)), "12:00");
        assert_eq!(CLOCK.when_label(UnixMillis(CLOCK.now.0 - DAY)), "Yesterday");
        assert_eq!(
            CLOCK.when_label(UnixMillis(CLOCK.now.0 - 3 * DAY)),
            "Sunday"
        );
        assert_eq!(
            CLOCK.when_label(UnixMillis(CLOCK.now.0 - 30 * DAY)),
            "5 Oct"
        );
        assert_eq!(
            CLOCK.when_label(UnixMillis(CLOCK.now.0 - 400 * DAY)),
            "30 Sep 2025"
        );
    }

    #[test]
    fn ages_count_minutes_then_hours() {
        assert_eq!(
            CLOCK.age_label(UnixMillis(CLOCK.now.0 - 20_000)),
            "just now"
        );
        assert_eq!(
            CLOCK.age_label(UnixMillis(CLOCK.now.0 - 300_000)),
            "5 min ago"
        );
        assert_eq!(
            CLOCK.age_label(UnixMillis(CLOCK.now.0 - 3 * HOUR)),
            "3 hr ago"
        );
        assert_eq!(CLOCK.full_label(CLOCK.now), "Wednesday 4 Nov, 13:00");
    }
}
