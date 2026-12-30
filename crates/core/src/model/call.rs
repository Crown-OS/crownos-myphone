use super::time::UnixMillis;
use crate::util::phone_number::same_line;

/// How the ids of the hands-free link's calls begin: they are D-Bus paths. The
/// phone's own ids are not.
const HANDS_FREE_ID: char = '/';

/// What became of a call in the phone's call log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CallKind {
    Incoming,
    Outgoing,
    Missed,
    Voicemail,
    Rejected,
    Blocked,
    AnsweredElsewhere,
    Other,
}

impl CallKind {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Incoming => "Incoming",
            Self::Outgoing => "Outgoing",
            Self::Missed => "Missed",
            Self::Voicemail => "Voicemail",
            Self::Rejected => "Declined",
            Self::Blocked => "Blocked",
            Self::AnsweredElsewhere => "Answered elsewhere",
            Self::Other => "Call",
        }
    }

    /// Calls the user never picked up, which Recents marks in red.
    #[must_use]
    pub const fn is_missed(self) -> bool {
        matches!(self, Self::Missed)
    }
}

/// One row of the phone's call log.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RecentCall {
    pub id: String,
    pub number: String,
    pub name: Option<String>,
    pub kind: CallKind,
    pub started: UnixMillis,
    pub duration_s: u32,
    pub is_new: bool,
    pub sim_slot: Option<u8>,
}

impl RecentCall {
    /// The contact's name, or the number when the phone does not know it.
    #[must_use]
    pub fn caller(&self) -> &str {
        caller(self.name.as_deref(), &self.number)
    }
}

/// Where a call on the phone's line stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CallPhase {
    Ringing,
    Dialing,
    Active,
    Held,
    Ended,
}

impl CallPhase {
    const fn is_connected(self) -> bool {
        matches!(self, Self::Active | Self::Held)
    }
}

/// One report of a call, as the phone or the hands-free link sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallReport {
    pub id: String,
    pub number: String,
    pub name: Option<String>,
    pub phase: CallPhase,
    pub answered: Option<UnixMillis>,
}

/// The call a phone is in.
///
/// The same call can be reported twice, by the phone and by the Bluetooth
/// hands-free link, under two ids. Every id is remembered so that either one
/// ends it, and the newest is the one to act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveCall {
    ids: Vec<String>,
    pub number: String,
    pub name: Option<String>,
    pub phase: CallPhase,
    pub answered: Option<UnixMillis>,
}

impl LiveCall {
    fn new(report: &CallReport) -> Self {
        Self {
            ids: vec![report.id.clone()],
            number: report.number.clone(),
            name: report.name.clone(),
            phase: report.phase,
            answered: report.answered,
        }
    }

    /// The id to answer, decline or hang up by.
    #[must_use]
    pub fn id(&self) -> &str {
        self.ids.last().map_or("", String::as_str)
    }

    #[must_use]
    pub fn caller(&self) -> &str {
        caller(self.name.as_deref(), &self.number)
    }

    fn describes(&self, report: &CallReport) -> bool {
        self.ids.contains(&report.id) || same_line(&self.number, &report.number)
    }

    /// Whether `reports`, every call the phone itself reports, shows that this
    /// one ended. Only the hands-free link can say that of its own calls.
    fn is_over(&self, reports: &[CallReport]) -> bool {
        self.ids.iter().all(|id| {
            !id.starts_with(HANDS_FREE_ID) && !reports.iter().any(|report| report.id == *id)
        })
    }

    fn merge(&mut self, report: &CallReport) {
        if !self.ids.contains(&report.id) {
            self.ids.push(report.id.clone());
        }
        if report.name.is_some() {
            self.name.clone_from(&report.name);
        }
        if self.number.is_empty() {
            self.number.clone_from(&report.number);
        }
        // A delayed setup event can arrive after the current call snapshot.
        if !self.phase.is_connected() || report.phase.is_connected() {
            self.phase = report.phase;
        }
        self.answered = self.answered.or(report.answered);
    }

    /// The call `slot` holds once `report` is taken into account. A second
    /// call waiting behind a connected one is left to the phone.
    pub fn follow(slot: &mut Option<Self>, report: &CallReport) {
        match slot {
            Some(call) if call.describes(report) => match report.phase {
                CallPhase::Ended => *slot = None,
                _ => call.merge(report),
            },
            Some(call) if report.phase == CallPhase::Active && !call.phase.is_connected() => {
                *slot = Some(Self::new(report));
            }
            Some(_) => {}
            None if report.phase != CallPhase::Ended => *slot = Some(Self::new(report)),
            None => {}
        }
    }

    /// The call `slot` holds once `reports` is known to be every call the
    /// phone itself reports, however many reports before it were lost.
    pub fn settle(slot: &mut Option<Self>, reports: &[CallReport]) {
        if slot.as_ref().is_some_and(|call| call.is_over(reports)) {
            *slot = None;
        }
        for report in reports {
            Self::follow(slot, report);
        }
    }
}

fn caller<'a>(name: Option<&'a str>, number: &'a str) -> &'a str {
    match name.filter(|name| !name.trim().is_empty()) {
        Some(name) => name,
        None if number.is_empty() => "Unknown caller",
        None => number,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(id: &str, number: &str, phase: CallPhase) -> CallReport {
        CallReport {
            id: id.to_owned(),
            number: number.to_owned(),
            name: None,
            phase,
            answered: None,
        }
    }

    #[test]
    fn a_delayed_ringing_event_cannot_reopen_an_answered_call() {
        let mut call = None;
        LiveCall::follow(&mut call, &report("1", "555", CallPhase::Active));
        LiveCall::follow(&mut call, &report("1", "555", CallPhase::Ringing));
        assert_eq!(call.map(|call| call.phase), Some(CallPhase::Active));
    }

    #[test]
    fn a_ringing_call_is_followed_until_it_ends() {
        let mut call = None;
        LiveCall::follow(&mut call, &report("1", "555", CallPhase::Ringing));
        assert_eq!(
            call.as_ref().map(|call| call.phase),
            Some(CallPhase::Ringing)
        );
        LiveCall::follow(&mut call, &report("1", "555", CallPhase::Active));
        assert_eq!(
            call.as_ref().map(|call| call.phase),
            Some(CallPhase::Active)
        );
        LiveCall::follow(&mut call, &report("1", "555", CallPhase::Ended));
        assert_eq!(call, None);
    }

    #[test]
    fn a_call_reported_under_two_ids_ends_by_either_and_acts_on_the_newest() {
        let mut call = None;
        LiveCall::follow(
            &mut call,
            &report("llts-7", "+447700900123", CallPhase::Active),
        );
        LiveCall::follow(
            &mut call,
            &report("/org/ofono/call1", "07700900123", CallPhase::Active),
        );
        assert_eq!(call.as_ref().map(LiveCall::id), Some("/org/ofono/call1"));
        LiveCall::follow(&mut call, &report("llts-7", "", CallPhase::Ended));
        assert_eq!(call, None);
    }

    #[test]
    fn a_waiting_call_does_not_displace_the_connected_one() {
        let mut call = None;
        LiveCall::follow(&mut call, &report("a", "111111111", CallPhase::Active));
        LiveCall::follow(&mut call, &report("b", "222222222", CallPhase::Ringing));
        LiveCall::follow(&mut call, &report("b", "222222222", CallPhase::Ended));
        assert_eq!(call.as_ref().map(LiveCall::id), Some("a"));
    }

    #[test]
    fn a_call_missing_from_the_phones_list_is_over_unless_hands_free_holds_it() {
        let active = |id: &str| report(id, "555", CallPhase::Active);
        let mut call = None;
        LiveCall::settle(&mut call, &[active("llts-7")]);
        assert_eq!(call.as_ref().map(LiveCall::id), Some("llts-7"));
        LiveCall::settle(&mut call, &[]);
        assert_eq!(call, None);

        LiveCall::follow(&mut call, &active("/org/ofono/call1"));
        LiveCall::settle(&mut call, &[]);
        assert_eq!(call.as_ref().map(LiveCall::id), Some("/org/ofono/call1"));
    }

    #[test]
    fn the_caller_falls_back_to_the_number_then_to_unknown() {
        let mut call = report("1", "", CallPhase::Ringing);
        assert_eq!(LiveCall::new(&call).caller(), "Unknown caller");
        call.number = "555".to_owned();
        assert_eq!(LiveCall::new(&call).caller(), "555");
        call.name = Some("Ada".to_owned());
        assert_eq!(LiveCall::new(&call).caller(), "Ada");
    }
}
