use super::time::UnixMillis;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActivityProgress {
    pub value: u32,
    pub max: u32,
    pub indeterminate: bool,
}

impl ActivityProgress {
    /// How far along it is, `0..=1`; `None` while indeterminate.
    #[must_use]
    pub fn fraction(self) -> Option<f32> {
        if self.indeterminate || self.max == 0 {
            return None;
        }
        Some((f64::from(self.value.min(self.max)) / f64::from(self.max)) as f32)
    }
}

/// A clock the activity shows, counting up from or down to `base`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActivityClock {
    pub base: UnixMillis,
    pub counts_down: bool,
}

impl ActivityClock {
    /// Whole seconds it reads at `now`.
    #[must_use]
    pub const fn reading(self, now: UnixMillis) -> u64 {
        if self.counts_down {
            now.secs_until(self.base)
        } else {
            self.base.secs_until(now)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ActivityAction {
    pub id: String,
    pub label: String,
}

/// One of the phone's ongoing activities: a timer, a delivery, a navigation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LiveActivity {
    pub id: String,
    pub app: String,
    pub title: String,
    pub text: String,
    pub progress: Option<ActivityProgress>,
    pub clock: Option<ActivityClock>,
    pub actions: Vec<ActivityAction>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_a_clamped_fraction_unless_indeterminate() {
        let half = ActivityProgress {
            value: 5,
            max: 10,
            indeterminate: false,
        };
        assert_eq!(half.fraction(), Some(0.5));
        let over = ActivityProgress { value: 20, ..half };
        assert_eq!(over.fraction(), Some(1.0));
        let spinning = ActivityProgress {
            indeterminate: true,
            ..half
        };
        assert_eq!(spinning.fraction(), None);
    }

    #[test]
    fn clocks_count_both_ways() {
        let now = UnixMillis(100_000);
        let up = ActivityClock {
            base: UnixMillis(40_000),
            counts_down: false,
        };
        assert_eq!(up.reading(now), 60);
        let down = ActivityClock {
            base: UnixMillis(130_000),
            counts_down: true,
        };
        assert_eq!(down.reading(now), 30);
        assert_eq!(down.reading(UnixMillis(200_000)), 0);
    }
}
