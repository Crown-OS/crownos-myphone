//! The devices crownlink lists, kept current from its events, and what each
//! event means for the window.

use crownlink_linux::ipc::proto::{Battery, DeviceId, DeviceInfo, Event, FeatureState};
use crownos_myphone_core::{bridge::link::LinkEvent, model::device::Phone};

use crate::convert::{self, device_key};

/// What an event leaves to be fetched before the next one is applied.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Followup {
    Settled,
    /// These devices just connected: read what they publish.
    Probe(Vec<DeviceId>),
    /// The event named a device the listing lacks.
    Relist,
}

#[derive(Debug, Default)]
pub(crate) struct Roster {
    devices: Vec<DeviceInfo>,
}

impl Roster {
    /// Replaces the listing; returns the devices connected now that were not.
    pub(crate) fn seed(&mut self, devices: Vec<DeviceInfo>) -> Vec<DeviceId> {
        let arrived = devices
            .iter()
            .filter(|device| device.connected && !self.is_connected(device.id))
            .map(|device| device.id)
            .collect();
        self.devices = devices;
        arrived
    }

    pub(crate) fn phones(&self) -> Vec<Phone> {
        self.devices.iter().filter_map(convert::phone).collect()
    }

    fn is_connected(&self, id: DeviceId) -> bool {
        self.devices
            .iter()
            .any(|device| device.id == id && device.connected)
    }

    fn device(&mut self, id: DeviceId) -> Option<&mut DeviceInfo> {
        self.devices.iter_mut().find(|device| device.id == id)
    }

    /// Applies `event`, adding what the window should hear to `out`.
    pub(crate) fn apply(&mut self, event: Event, out: &mut Vec<LinkEvent>) -> Followup {
        match event {
            Event::DevicesChanged(changed) => {
                let arrived = self.seed(changed.devices);
                out.push(LinkEvent::Phones(self.phones()));
                return Followup::Probe(arrived);
            }
            Event::DeviceConnected(changed) => {
                let Some(device) = self.device(changed.id) else {
                    return Followup::Relist;
                };
                let arrived = changed.connected && !device.connected;
                device.connected = changed.connected;
                device.name = changed.name;
                out.push(LinkEvent::Phones(self.phones()));
                if arrived {
                    return Followup::Probe(vec![changed.id]);
                }
            }
            Event::BatteryChanged(changed) => {
                if let Some(device) = self.device(changed.id) {
                    device.battery = Some(Battery {
                        percent: changed.percent,
                        charging: changed.charging,
                    });
                    out.push(LinkEvent::Phones(self.phones()));
                }
            }
            Event::FeatureChanged(changed) => {
                if let Some(device) = self.device(changed.id) {
                    let (allowed, running) = match changed.state {
                        FeatureState::Disabled => (false, false),
                        FeatureState::Enabled => (true, false),
                        FeatureState::Active => (true, true),
                    };
                    let feature = changed.feature;
                    device.features = if allowed {
                        device.features.with(feature)
                    } else {
                        device.features.without(feature)
                    };
                    device.active = if running {
                        device.active.with(feature)
                    } else {
                        device.active.without(feature)
                    };
                    out.push(LinkEvent::Phones(self.phones()));
                }
            }
            Event::FeatureFailed(failed) => {
                if let Some(service) = convert::service(failed.feature) {
                    out.push(LinkEvent::ServiceFailed {
                        device: device_key(failed.id),
                        service,
                        reason: failed.reason,
                    });
                }
            }
            Event::CallStateChanged(changed) => out.push(LinkEvent::Call {
                device: device_key(changed.id),
                report: convert::call_report(&changed.call),
            }),
            Event::CollectionsChanged(changed) => {
                let (calls, contacts) = convert::counts(changed.collections);
                out.push(LinkEvent::Collections {
                    device: device_key(changed.id),
                    calls,
                    contacts,
                });
            }
            Event::FocusChanged(changed) => out.push(LinkEvent::Focus {
                device: device_key(changed.id),
                focus: Some(convert::focus(changed.focus)),
            }),
            Event::LiveActivitiesChanged(changed) => out.push(LinkEvent::Activities {
                device: device_key(changed.id),
                activities: convert::activities(changed.activities),
            }),
            Event::AudioRoutesChanged(changed) => out.push(LinkEvent::PhoneHeadsets {
                device: device_key(changed.id),
                headsets: Some(convert::headsets(changed.routes)),
            }),
            Event::CaptureFinished(finished) => out.push(LinkEvent::CaptureFinished {
                capture: finished.capture,
                outcome: convert::capture_outcome(finished.status),
            }),
            _ => {}
        }
        Followup::Settled
    }
}

#[cfg(test)]
mod tests {
    use crownlink_linux::ipc::proto::{self as proto, DeviceClass, Feature, FeatureSet, LinkKind};
    use crownos_myphone_core::model::device::Service;

    use super::*;

    const PIXEL: DeviceId = DeviceId([1; 32]);

    fn pixel(connected: bool) -> DeviceInfo {
        DeviceInfo {
            id: PIXEL,
            name: "Pixel".to_owned(),
            class: DeviceClass::Phone,
            trusted: true,
            connected,
            link: LinkKind::Lan,
            battery: None,
            features: FeatureSet::EMPTY,
            active: FeatureSet::EMPTY,
        }
    }

    #[test]
    fn a_device_connecting_is_probed_once() {
        let mut roster = Roster::default();
        assert!(roster.seed(vec![pixel(false)]).is_empty());
        let mut out = Vec::new();
        let connected = proto::DeviceConnected {
            id: PIXEL,
            name: "Pixel 9".to_owned(),
            connected: true,
        };
        assert_eq!(
            roster.apply(Event::DeviceConnected(connected.clone()), &mut out),
            Followup::Probe(vec![PIXEL])
        );
        assert_eq!(
            roster.apply(Event::DeviceConnected(connected), &mut out),
            Followup::Settled
        );
        assert!(matches!(&out[..], [LinkEvent::Phones(phones), ..] if phones[0].name == "Pixel 9"));
    }

    #[test]
    fn an_unknown_device_asks_for_the_listing() {
        let mut roster = Roster::default();
        let followup = roster.apply(
            Event::DeviceConnected(proto::DeviceConnected {
                id: PIXEL,
                name: "Pixel".to_owned(),
                connected: true,
            }),
            &mut Vec::new(),
        );
        assert_eq!(followup, Followup::Relist);
    }

    #[test]
    fn feature_states_set_what_is_allowed_and_running() {
        let mut roster = Roster::default();
        roster.seed(vec![pixel(true)]);
        let mut out = Vec::new();
        roster.apply(
            Event::FeatureChanged(proto::FeatureChanged {
                id: PIXEL,
                feature: Feature::Cast,
                state: FeatureState::Active,
            }),
            &mut out,
        );
        let phones = roster.phones();
        assert!(phones[0].allows(Service::Cast) && phones[0].is_running(Service::Cast));
        roster.apply(
            Event::FeatureChanged(proto::FeatureChanged {
                id: PIXEL,
                feature: Feature::Cast,
                state: FeatureState::Enabled,
            }),
            &mut out,
        );
        let phones = roster.phones();
        assert!(phones[0].allows(Service::Cast) && !phones[0].is_running(Service::Cast));
    }
}
