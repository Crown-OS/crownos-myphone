//! What crownlink's events mean for the window. Which devices are connected
//! and what they share is crownlink's own [`Roster`] to say.

use crownlink_linux::{
    client::{Gained, LinkId, Lost, Roster, Update},
    ipc::proto::{DeviceId, DeviceInfo, Event, Feature, FeatureSet},
};
use crownos_myphone_core::{bridge::link::LinkEvent, model::device::Phone};

use crate::convert::{self, device_key};

/// What an event leaves to be fetched.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Followup {
    Settled,
    /// Features that devices just began to share: read what they publish.
    Read(Vec<Gained>),
    /// An event before this one was lost: list the devices before the next.
    Relist,
}

/// What a request needs its device to share until the answer comes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Terms {
    link: LinkId,
    features: FeatureSet,
}

#[derive(Debug, Default)]
pub(crate) struct Phones {
    roster: Roster,
}

impl Phones {
    /// Replaces the listing, adding what the window should hear to `out`;
    /// returns what devices share now and did not.
    pub(crate) fn seed(
        &mut self,
        devices: Vec<DeviceInfo>,
        out: &mut Vec<LinkEvent>,
    ) -> Vec<Gained> {
        let changes = self.roster.adopt(devices);
        self.tell(&changes.lost, out);
        changes.gained
    }

    pub(crate) fn everything_shared(&self) -> Vec<Gained> {
        self.roster.everything_shared().collect()
    }

    pub(crate) fn shared(&self, id: DeviceId) -> FeatureSet {
        self.roster.shared(id)
    }

    /// The terms of a request about `features` made now; `None` when `id`
    /// does not share them, which is crownlink's to refuse.
    pub(crate) fn terms(&self, id: DeviceId, features: FeatureSet) -> Option<Terms> {
        let link = self.roster.device(id)?.link()?;
        let terms = Terms { link, features };
        self.hold(&terms).then_some(terms)
    }

    /// Whether the device has shared what `terms` need ever since.
    pub(crate) fn hold(&self, terms: &Terms) -> bool {
        terms
            .features
            .iter()
            .all(|feature| self.roster.is_current(terms.link, feature))
    }

    /// Applies `event`, adding what the window should hear to `out`.
    pub(crate) fn apply(&mut self, event: Event, out: &mut Vec<LinkEvent>) -> Followup {
        let followup = match self.roster.apply(&event) {
            Update::Unchanged => Followup::Settled,
            Update::Changed(changes) => {
                self.tell(&changes.lost, out);
                Followup::Read(changes.gained)
            }
            Update::Relist => return Followup::Relist,
        };
        out.extend(self.report(event));
        followup
    }

    /// What a device published, unless it is for a feature it does not share.
    fn report(&self, event: Event) -> Option<LinkEvent> {
        let shares = |id, feature| self.shared(id).contains(feature);
        match event {
            Event::FeatureFailed(failed) => Some(LinkEvent::ServiceFailed {
                device: device_key(failed.id),
                service: convert::service(failed.feature)?,
                reason: failed.reason,
            }),
            Event::CallStateChanged(changed) => {
                shares(changed.id, Feature::Calls).then(|| LinkEvent::Call {
                    device: device_key(changed.id),
                    report: convert::call_report(&changed.call),
                })
            }
            Event::CollectionsChanged(changed) => Some(convert::collections(
                changed.id,
                changed.collections,
                self.shared(changed.id),
            )),
            Event::FocusChanged(changed) => {
                shares(changed.id, Feature::Focus).then(|| LinkEvent::Focus {
                    device: device_key(changed.id),
                    focus: Some(convert::focus(changed.focus)),
                })
            }
            Event::LiveActivitiesChanged(changed) => shares(changed.id, Feature::LiveActivities)
                .then(|| LinkEvent::Activities {
                    device: device_key(changed.id),
                    activities: convert::activities(changed.activities),
                }),
            Event::AudioRoutesChanged(changed) => {
                shares(changed.id, Feature::AudioHandoff).then(|| LinkEvent::PhoneHeadsets {
                    device: device_key(changed.id),
                    headsets: Some(convert::headsets(changed.routes)),
                })
            }
            Event::CaptureFinished(finished) => Some(LinkEvent::CaptureFinished {
                capture: finished.capture,
                outcome: convert::capture_outcome(finished.status),
            }),
            _ => None,
        }
    }

    fn tell(&self, lost: &[Lost], out: &mut Vec<LinkEvent>) {
        out.push(LinkEvent::Phones(self.listed()));
        for lost in lost {
            let withdrawn = lost.features.iter().filter_map(convert::service);
            out.extend(withdrawn.map(|service| LinkEvent::Withdrawn {
                device: device_key(lost.device),
                service,
            }));
        }
    }

    fn listed(&self) -> Vec<Phone> {
        self.roster
            .devices()
            .iter()
            .filter_map(|status| convert::phone(status.info()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crownlink_linux::ipc::proto::{
        self as proto, CallInfo, CallStatus, DeviceClass, FeatureState, LinkKind,
    };
    use crownos_myphone_core::model::device::Service;

    use super::*;

    const PIXEL: DeviceId = DeviceId([1; 32]);

    fn allowed() -> FeatureSet {
        FeatureSet::EMPTY.with(Feature::Calls).with(Feature::Cast)
    }

    fn pixel(connected: bool) -> DeviceInfo {
        DeviceInfo {
            id: PIXEL,
            name: "Pixel".to_owned(),
            class: DeviceClass::Phone,
            trusted: true,
            connected,
            link: LinkKind::Lan,
            battery: None,
            features: allowed(),
            active: FeatureSet::EMPTY,
        }
    }

    fn phones_of(devices: Vec<DeviceInfo>) -> Phones {
        let mut phones = Phones::default();
        phones.seed(devices, &mut Vec::new());
        phones
    }

    fn connection(connected: bool) -> Event {
        Event::DeviceConnected(proto::DeviceConnected {
            id: PIXEL,
            name: "Pixel 9".to_owned(),
            connected,
        })
    }

    fn feature(feature: Feature, state: FeatureState) -> Event {
        Event::FeatureChanged(proto::FeatureChanged {
            id: PIXEL,
            feature,
            state,
        })
    }

    fn call() -> Event {
        Event::CallStateChanged(proto::CallStateChanged {
            id: PIXEL,
            call: CallInfo {
                call_id: "7".to_owned(),
                number: "555".to_owned(),
                contact_name: None,
                status: CallStatus::Ringing,
                answered_unix_ms: None,
            },
        })
    }

    fn withdrawn(out: &[LinkEvent]) -> Vec<Service> {
        out.iter()
            .filter_map(|event| match event {
                LinkEvent::Withdrawn { service, .. } => Some(*service),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_device_connecting_is_read_once() {
        let mut phones = phones_of(vec![pixel(false)]);
        let mut out = Vec::new();
        let Followup::Read(gained) = phones.apply(connection(true), &mut out) else {
            panic!("a new connection is read");
        };
        assert_eq!(gained.len(), 1);
        assert_eq!(gained[0].features, allowed());
        assert!(matches!(&out[..], [LinkEvent::Phones(phones)] if phones[0].name == "Pixel 9"));
        assert_eq!(phones.apply(connection(true), &mut out), Followup::Settled);
    }

    #[test]
    fn an_unknown_device_asks_for_the_listing() {
        let mut phones = Phones::default();
        let followup = phones.apply(connection(true), &mut Vec::new());
        assert_eq!(followup, Followup::Relist);
    }

    #[test]
    fn feature_states_set_what_runs_but_only_the_listing_allows_one() {
        let mut phones = phones_of(vec![pixel(true)]);
        let mut out = Vec::new();
        phones.apply(feature(Feature::Cast, FeatureState::Active), &mut out);
        assert!(phones.listed()[0].is_running(Service::Cast));
        phones.apply(feature(Feature::Cast, FeatureState::Enabled), &mut out);
        let listed = phones.listed();
        assert!(listed[0].allows(Service::Cast) && !listed[0].is_running(Service::Cast));
        assert_eq!(
            phones.apply(feature(Feature::Focus, FeatureState::Active), &mut out),
            Followup::Relist
        );
        assert!(!phones.listed()[0].allows(Service::Focus));
    }

    #[test]
    fn a_disconnected_device_withdraws_all_it_shared() {
        let mut phones = phones_of(vec![pixel(true)]);
        let mut out = Vec::new();
        phones.apply(connection(false), &mut out);
        assert_eq!(withdrawn(&out), [Service::Calls, Service::Cast]);
        out.clear();
        phones.apply(call(), &mut out);
        assert_eq!(out, [], "a late event does not bring the call back");
    }

    #[test]
    fn terms_from_before_a_revocation_do_not_hold_after_a_new_grant() {
        let calls = FeatureSet::EMPTY.with(Feature::Calls);
        let cast = FeatureSet::EMPTY.with(Feature::Cast);
        let mut phones = phones_of(vec![pixel(true)]);
        let old = phones.terms(PIXEL, calls);
        let other = phones.terms(PIXEL, cast);
        let mut out = Vec::new();
        phones.apply(feature(Feature::Calls, FeatureState::Disabled), &mut out);
        assert_eq!(withdrawn(&out), [Service::Calls]);
        assert!(phones.terms(PIXEL, calls).is_none());

        phones.seed(vec![pixel(true)], &mut out);
        assert!(old.is_some_and(|terms| !phones.hold(&terms)));
        assert!(other.is_some_and(|terms| phones.hold(&terms)));
        assert!(phones.terms(PIXEL, calls).is_some());
    }
}
