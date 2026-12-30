//! crownlink's IPC types turned into the app's own, so nothing above the link
//! depends on the wire.

use std::path::{Path, PathBuf};

use crownlink_linux::ipc::proto::{
    self as proto, CallInfo, CallLogEntry, CallStatus, CaptureDestination, CaptureRequest,
    CaptureStatus, Collections, DeviceClass, DeviceId, DeviceInfo, DeviceLocation, Feature,
    FeatureSet, FocusInfo, PhoneKind, ScanFormat,
};
use crownos_myphone_core::bridge::link::LinkEvent;
use crownos_myphone_core::model::{
    activity::{ActivityAction, ActivityClock, ActivityProgress, LiveActivity},
    call::{CallKind, CallPhase, CallReport, RecentCall},
    capture::{CaptureKind, CaptureOutcome},
    contact::{Contact, ContactNumber, NumberLabel},
    counts::{CallCounts, ContactCounts},
    device::{BatteryLevel, DeviceClass as PhoneClass, DeviceKey, Phone, Service, Services},
    focus::{Focus, FocusMode},
    headset::{Headset, HeadsetOwner},
    location::Location,
    page::Page,
    time::UnixMillis,
    voicemail::Voicemail,
};

use crate::LinkError;

#[must_use]
pub const fn device_key(id: DeviceId) -> DeviceKey {
    DeviceKey(id.0)
}

#[must_use]
pub const fn device_id(key: DeviceKey) -> DeviceId {
    DeviceId(key.0)
}

#[must_use]
pub const fn feature(service: Service) -> Feature {
    match service {
        Service::Calls => Feature::Calls,
        Service::CallHistory => Feature::CallHistory,
        Service::Contacts => Feature::Contacts,
        Service::Messages => Feature::Messages,
        Service::Capture => Feature::Capture,
        Service::Cast => Feature::Cast,
        Service::AudioHandoff => Feature::AudioHandoff,
        Service::Focus => Feature::Focus,
        Service::LiveActivities => Feature::LiveActivities,
        Service::WifiSharing => Feature::WifiSharing,
        Service::FindMy => Feature::FindMy,
    }
}

#[must_use]
pub fn service(feature: Feature) -> Option<Service> {
    Service::ALL
        .into_iter()
        .find(|service| self::feature(*service) == feature)
}

fn services(features: FeatureSet) -> Services {
    features.iter().filter_map(service).collect()
}

/// The device as the window lists it; `None` for anything that is not a
/// trusted phone or tablet.
#[must_use]
pub fn phone(info: &DeviceInfo) -> Option<Phone> {
    let class = match info.class {
        DeviceClass::Phone => PhoneClass::Phone,
        DeviceClass::Tablet => PhoneClass::Tablet,
        DeviceClass::Watch | DeviceClass::Computer => return None,
    };
    info.trusted.then(|| Phone {
        key: device_key(info.id),
        name: info.name.clone(),
        class,
        connected: info.connected,
        battery: info.battery.map(|battery| BatteryLevel {
            percent: battery.percent,
            charging: battery.charging,
        }),
        allowed: services(info.features),
        running: services(info.active),
    })
}

#[must_use]
pub fn call_report(call: &CallInfo) -> CallReport {
    CallReport {
        id: call.call_id.clone(),
        number: call.number.clone(),
        name: call.contact_name.clone(),
        phase: match call.status {
            CallStatus::Ringing => CallPhase::Ringing,
            CallStatus::Dialing => CallPhase::Dialing,
            CallStatus::Active => CallPhase::Active,
            CallStatus::Held => CallPhase::Held,
            CallStatus::Ended => CallPhase::Ended,
        },
        answered: call.answered_unix_ms.map(UnixMillis),
    }
}

const fn call_kind(kind: proto::CallKind) -> CallKind {
    match kind {
        proto::CallKind::Incoming => CallKind::Incoming,
        proto::CallKind::Outgoing => CallKind::Outgoing,
        proto::CallKind::Missed => CallKind::Missed,
        proto::CallKind::Voicemail => CallKind::Voicemail,
        proto::CallKind::Rejected => CallKind::Rejected,
        proto::CallKind::Blocked => CallKind::Blocked,
        proto::CallKind::AnsweredElsewhere => CallKind::AnsweredElsewhere,
        proto::CallKind::Other(_) => CallKind::Other,
    }
}

fn recent_call(entry: CallLogEntry) -> RecentCall {
    RecentCall {
        id: entry.entry_id,
        number: entry.number,
        name: entry.name,
        kind: call_kind(entry.kind),
        started: UnixMillis(entry.start_unix_ms),
        duration_s: entry.duration_s,
        is_new: entry.is_new,
        sim_slot: entry.sim_slot,
    }
}

#[must_use]
pub fn recents(page: proto::CallLogPage) -> Page<RecentCall> {
    Page {
        items: page.items.into_iter().map(recent_call).collect(),
        next: page.next,
    }
}

fn voicemail(voicemail: proto::Voicemail) -> Voicemail {
    Voicemail {
        id: voicemail.voicemail_id,
        number: voicemail.number,
        name: voicemail.name,
        received: UnixMillis(voicemail.received_unix_ms),
        duration_s: voicemail.duration_s,
        heard: voicemail.heard,
        transcript: voicemail.transcript,
        transcript_truncated: voicemail.transcript_truncated,
        audio_key: voicemail.audio_key,
    }
}

#[must_use]
pub fn voicemails(page: proto::VoicemailPage) -> Page<Voicemail> {
    Page {
        items: page.items.into_iter().map(voicemail).collect(),
        next: page.next,
    }
}

fn number_label(kind: PhoneKind, label: Option<String>) -> NumberLabel {
    match (kind, label) {
        (PhoneKind::Mobile, _) => NumberLabel::Mobile,
        (PhoneKind::Home, _) => NumberLabel::Home,
        (PhoneKind::Work, _) => NumberLabel::Work,
        (PhoneKind::Main, _) => NumberLabel::Main,
        (PhoneKind::Other(_), Some(label)) if !label.trim().is_empty() => {
            NumberLabel::Custom(label)
        }
        (PhoneKind::Other(_), _) => NumberLabel::Other,
    }
}

fn contact(contact: proto::Contact) -> Contact {
    Contact {
        key: contact.contact_key,
        name: contact.name,
        starred: contact.starred,
        numbers: contact
            .phones
            .into_iter()
            .map(|phone| ContactNumber {
                number: phone.number,
                label: number_label(phone.kind, phone.label),
            })
            .collect(),
        emails: contact.emails,
        organization: contact.organization,
        photo_key: contact.photo_key,
    }
}

#[must_use]
pub fn contacts(page: proto::ContactPage) -> Page<Contact> {
    Page {
        items: page.items.into_iter().map(contact).collect(),
        next: page.next,
    }
}

/// The call and contact counters; the messages counters are Messages' own.
#[must_use]
pub fn counts(collections: Collections) -> (Option<CallCounts>, Option<ContactCounts>) {
    let calls = collections.calls.map(|calls| CallCounts {
        call_log_revision: calls.call_log_revision,
        voicemail_revision: calls.voicemail_revision,
        missed: calls.missed,
        unheard_voicemails: calls.unheard_voicemails,
        voicemail_audio: calls.can(proto::CallCounters::VOICEMAIL_AUDIO),
        voicemail_transcripts: calls.can(proto::CallCounters::VOICEMAIL_TRANSCRIPTS),
    });
    let contacts = collections.contacts.map(|contacts| ContactCounts {
        revision: contacts.revision,
        count: contacts.count,
        photos: contacts.can(proto::ContactCounters::PHOTOS),
    });
    (calls, contacts)
}

/// The counters `id` publishes, less those of a feature not in `shared`.
#[must_use]
pub fn collections(id: DeviceId, collections: Collections, shared: FeatureSet) -> LinkEvent {
    let (calls, contacts) = counts(collections);
    LinkEvent::Collections {
        device: device_key(id),
        calls: calls.filter(|_| shared.contains(Feature::CallHistory)),
        contacts: contacts.filter(|_| shared.contains(Feature::Contacts)),
    }
}

#[must_use]
pub fn focus(focus: FocusInfo) -> Focus {
    Focus {
        mode: match focus.mode {
            proto::FocusMode::Off => FocusMode::Off,
            proto::FocusMode::DoNotDisturb => FocusMode::DoNotDisturb,
            proto::FocusMode::Named(name) => FocusMode::Named(name),
        },
        until: focus.until_unix_ms.map(UnixMillis),
    }
}

/// An activity as the window lists it. Buttons that want typed text, such as
/// an inline reply, are left out: `live_activity_action` carries no text.
fn activity(activity: proto::LiveActivity) -> LiveActivity {
    LiveActivity {
        id: activity.id,
        app: activity.app,
        title: activity.title,
        text: activity.text,
        progress: activity.progress.map(|progress| ActivityProgress {
            value: progress.value,
            max: progress.max,
            indeterminate: progress.indeterminate,
        }),
        clock: activity.chronometer.map(|clock| ActivityClock {
            base: UnixMillis(clock.base_unix_ms),
            counts_down: clock.counts_down,
        }),
        actions: activity
            .actions
            .into_iter()
            .filter(|action| !action.accepts_text)
            .map(|action| ActivityAction {
                id: action.id,
                label: action.label,
            })
            .collect(),
    }
}

#[must_use]
pub fn activities(activities: Vec<proto::LiveActivity>) -> Vec<LiveActivity> {
    activities.into_iter().map(activity).collect()
}

#[must_use]
pub fn headsets(routes: proto::AudioRoutes) -> Vec<Headset> {
    routes
        .headsets
        .into_iter()
        .map(|headset| Headset {
            address: headset.address,
            name: headset.name,
            connected: headset.connected,
        })
        .collect()
}

#[must_use]
pub const fn headset_owner(owner: HeadsetOwner) -> proto::HeadsetOwner {
    match owner {
        HeadsetOwner::Computer => proto::HeadsetOwner::Computer,
        HeadsetOwner::Phone => proto::HeadsetOwner::Device,
    }
}

#[must_use]
pub const fn location(location: DeviceLocation) -> Location {
    Location {
        latitude: location.latitude,
        longitude: location.longitude,
        accuracy_m: location.accuracy_m,
        altitude_m: location.altitude_m,
        fixed_at: UnixMillis(location.fix_unix_ms),
    }
}

/// A capture saved into `folder`. MyPhone never asks to paste: the window
/// focused when it asks is its own.
pub fn capture_request(kind: CaptureKind, folder: &Path) -> Result<CaptureRequest, LinkError> {
    let folder = folder
        .to_str()
        .ok_or_else(|| LinkError::UnnamedFolder(folder.display().to_string()))?;
    Ok(CaptureRequest {
        kind: match kind {
            CaptureKind::Photo => proto::CaptureKind::Photo,
            CaptureKind::ScanPdf => proto::CaptureKind::Scan(ScanFormat::Pdf),
            CaptureKind::ScanJpeg => proto::CaptureKind::Scan(ScanFormat::Jpeg),
            CaptureKind::Sketch => proto::CaptureKind::Sketch,
        },
        destination: CaptureDestination::Folder(folder.to_owned()),
    })
}

#[must_use]
pub fn capture_outcome(status: CaptureStatus) -> CaptureOutcome {
    match status {
        CaptureStatus::Pending => CaptureOutcome::Pending,
        CaptureStatus::Saved { path, mime }
        | CaptureStatus::Pasted { path, mime }
        | CaptureStatus::OnClipboard { path, mime } => CaptureOutcome::Saved {
            path: PathBuf::from(path),
            mime,
        },
        CaptureStatus::Cancelled => CaptureOutcome::Cancelled,
        CaptureStatus::Failed(reason) => CaptureOutcome::Failed(reason),
    }
}

#[cfg(test)]
mod tests {
    use crownlink_linux::ipc::proto::{Battery, LinkKind};

    use super::*;

    fn info(class: DeviceClass, trusted: bool) -> DeviceInfo {
        DeviceInfo {
            id: DeviceId([7; 32]),
            name: "Pixel".to_owned(),
            class,
            trusted,
            connected: true,
            link: LinkKind::Lan,
            battery: Some(Battery {
                percent: 81,
                charging: false,
            }),
            features: FeatureSet::EMPTY
                .with(Feature::CallHistory)
                .with(Feature::Cast)
                .with(Feature::Mirror),
            active: FeatureSet::EMPTY.with(Feature::Cast),
        }
    }

    #[test]
    fn only_trusted_phones_and_tablets_are_listed() {
        let phone = phone(&info(DeviceClass::Phone, true));
        let phone = phone.as_ref();
        assert_eq!(phone.map(|phone| phone.key), Some(DeviceKey([7; 32])));
        assert!(phone.is_some_and(|phone| phone.allows(Service::CallHistory)));
        assert!(phone.is_some_and(|phone| !phone.allows(Service::Contacts)));
        assert!(phone.is_some_and(|phone| phone.is_running(Service::Cast)));
        assert!(super::phone(&info(DeviceClass::Computer, true)).is_none());
        assert!(super::phone(&info(DeviceClass::Phone, false)).is_none());
    }

    #[test]
    fn every_service_maps_to_its_feature_and_back() {
        for service in Service::ALL {
            assert_eq!(super::service(feature(service)), Some(service));
        }
        assert_eq!(super::service(Feature::Mirror), None);
    }

    #[test]
    fn numbers_keep_custom_labels_only_when_the_kind_has_none() {
        assert_eq!(
            number_label(PhoneKind::Other(0), Some("Boat".to_owned())),
            NumberLabel::Custom("Boat".to_owned())
        );
        assert_eq!(number_label(PhoneKind::Other(9), None), NumberLabel::Other);
        assert_eq!(
            number_label(PhoneKind::Work, Some("Desk".to_owned())),
            NumberLabel::Work
        );
    }

    #[test]
    fn captures_go_to_a_folder_and_come_back_saved() {
        let request = capture_request(CaptureKind::ScanPdf, Path::new("/home/ada/Documents"));
        assert_eq!(
            request,
            Ok(CaptureRequest {
                kind: proto::CaptureKind::Scan(ScanFormat::Pdf),
                destination: CaptureDestination::Folder("/home/ada/Documents".to_owned()),
            })
        );
        let saved = capture_outcome(CaptureStatus::Saved {
            path: "/home/ada/Documents/scan.pdf".to_owned(),
            mime: "application/pdf".to_owned(),
        });
        assert_eq!(
            saved,
            CaptureOutcome::Saved {
                path: PathBuf::from("/home/ada/Documents/scan.pdf"),
                mime: "application/pdf".to_owned(),
            }
        );
    }

    #[test]
    fn text_actions_are_left_out_of_activities() {
        let converted = activity(proto::LiveActivity {
            id: "timer".to_owned(),
            package: "com.example.clock".to_owned(),
            app: "Clock".to_owned(),
            title: "Pasta".to_owned(),
            text: "8 min left".to_owned(),
            short_text: None,
            category: None,
            progress: None,
            chronometer: None,
            promoted: true,
            color_argb: None,
            actions: vec![
                proto::LiveAction {
                    id: "stop".to_owned(),
                    label: "Stop".to_owned(),
                    accepts_text: false,
                },
                proto::LiveAction {
                    id: "reply".to_owned(),
                    label: "Reply".to_owned(),
                    accepts_text: true,
                },
            ],
        });
        assert_eq!(
            converted.actions,
            [ActivityAction {
                id: "stop".to_owned(),
                label: "Stop".to_owned(),
            }]
        );
    }
}
