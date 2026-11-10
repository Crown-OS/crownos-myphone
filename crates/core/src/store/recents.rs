use crate::{model::call::RecentCall, store::search::matches_call, util::phone_number::same_line};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RecentsFilter {
    #[default]
    All,
    Missed,
}

/// One row of Recents: back-to-back calls with one caller, of one sort,
/// collapsed into the newest of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RecentRow {
    /// Where the newest call of the run sits in the call log.
    pub index: usize,
    pub count: u32,
}

/// The rows Recents shows for `calls`, newest first.
#[must_use]
pub fn recent_rows(calls: &[RecentCall], filter: RecentsFilter, query: &str) -> Vec<RecentRow> {
    let mut rows: Vec<RecentRow> = Vec::new();
    let mut previous: Option<&RecentCall> = None;
    for (index, call) in calls.iter().enumerate() {
        if filter == RecentsFilter::Missed && !call.kind.is_missed() || !matches_call(call, query) {
            continue;
        }
        let continues = previous.is_some_and(|last| {
            last.kind.is_missed() == call.kind.is_missed() && same_line(&last.number, &call.number)
        });
        match rows.last_mut() {
            Some(row) if continues => row.count += 1,
            _ => rows.push(RecentRow { index, count: 1 }),
        }
        previous = Some(call);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{call::CallKind, time::UnixMillis};

    fn call(id: &str, number: &str, kind: CallKind) -> RecentCall {
        RecentCall {
            id: id.to_owned(),
            number: number.to_owned(),
            name: None,
            kind,
            started: UnixMillis(0),
            duration_s: 0,
            is_new: false,
            sim_slot: None,
        }
    }

    #[test]
    fn repeated_calls_collapse_and_missed_ones_stand_apart() {
        let calls = [
            call("5", "(415) 555-0100", CallKind::Missed),
            call("4", "+1 415 555 0100", CallKind::Missed),
            call("3", "4155550100", CallKind::Incoming),
            call("2", "4155550199", CallKind::Outgoing),
            call("1", "4155550100", CallKind::Missed),
        ];
        let rows = recent_rows(&calls, RecentsFilter::All, "");
        assert_eq!(
            rows,
            [
                RecentRow { index: 0, count: 2 },
                RecentRow { index: 2, count: 1 },
                RecentRow { index: 3, count: 1 },
                RecentRow { index: 4, count: 1 },
            ]
        );
        let missed = recent_rows(&calls, RecentsFilter::Missed, "");
        assert_eq!(missed, [RecentRow { index: 0, count: 3 },]);
    }

    #[test]
    fn the_query_narrows_the_rows() {
        let calls = [
            call("2", "5550199", CallKind::Outgoing),
            call("1", "5550100", CallKind::Missed),
        ];
        let rows = recent_rows(&calls, RecentsFilter::All, "0100");
        assert_eq!(rows, [RecentRow { index: 1, count: 1 }]);
    }
}
