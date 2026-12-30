use std::path::PathBuf;

use crate::model::{
    activity::LiveActivity,
    call::{CallReport, RecentCall},
    capture::{CaptureKind, CaptureOutcome},
    contact::Contact,
    counts::{CallCounts, ContactCounts},
    device::{DeviceKey, Phone, Service},
    focus::Focus,
    headset::{Headset, HeadsetOwner},
    location::Location,
    page::Page,
    voicemail::Voicemail,
};

/// The paged collections the phone serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Collection {
    Recents,
    Voicemail,
    Contacts,
}

/// What a fetched blob is for, which decides the feature it is fetched under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlobUse {
    ContactPhoto,
    VoicemailAudio,
}

/// The streams this app starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stream {
    /// One of the phone's apps, shown on this computer.
    Cast,
    /// The phone's media audio, played here.
    AudioHere,
    /// This computer's audio, played on the phone.
    AudioOnPhone,
}

impl Stream {
    #[must_use]
    pub const fn service(self) -> Service {
        match self {
            Self::Cast => Service::Cast,
            Self::AudioHere | Self::AudioOnPhone => Service::AudioHandoff,
        }
    }
}

/// What the window asks of crownlink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkCommand {
    Load {
        device: DeviceKey,
        collection: Collection,
        cursor: Option<String>,
    },
    FetchBlob {
        device: DeviceKey,
        blob: BlobUse,
        key: String,
    },
    Dial {
        device: DeviceKey,
        number: String,
    },
    Answer {
        call_id: String,
    },
    Decline {
        call_id: String,
    },
    HangUp {
        call_id: String,
    },
    Ring {
        device: DeviceKey,
    },
    StopRinging {
        device: DeviceKey,
    },
    Locate {
        device: DeviceKey,
    },
    Start {
        device: DeviceKey,
        stream: Stream,
    },
    Stop {
        device: DeviceKey,
        service: Service,
    },
    MoveHeadset {
        device: DeviceKey,
        address: String,
        to: HeadsetOwner,
    },
    RefreshHeadsets {
        device: DeviceKey,
    },
    ShareWifi {
        device: DeviceKey,
        ssid: String,
    },
    RequestWifi {
        device: DeviceKey,
        ssid: String,
    },
    Capture {
        device: DeviceKey,
        kind: CaptureKind,
        folder: PathBuf,
    },
    CancelCapture {
        capture: u32,
    },
    /// Ask where a capture stands, in case its `CaptureFinished` was lost.
    CheckCapture {
        capture: u32,
    },
    LiveAction {
        device: DeviceKey,
        activity: String,
        action: String,
    },
}

/// A command whose only answer is whether crownlink carried it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Dial,
    Answer,
    Decline,
    HangUp,
    Ring,
    StopRinging,
    Start(Stream),
    Stop(Service),
    MoveHeadset(HeadsetOwner),
    ShareWifi,
    RequestWifi,
    LiveAction,
}

impl Action {
    /// The headline of the toast when it fails.
    #[must_use]
    pub const fn failure(self) -> &'static str {
        match self {
            Self::Dial => "Couldn't place the call",
            Self::Answer => "Couldn't answer the call",
            Self::Decline => "Couldn't decline the call",
            Self::HangUp => "Couldn't end the call",
            Self::Ring => "Couldn't ring the phone",
            Self::StopRinging => "Couldn't stop the ringing",
            Self::Start(Stream::Cast) => "Couldn't start casting",
            Self::Start(_) => "Couldn't move the audio",
            Self::Stop(_) => "Couldn't stop",
            Self::MoveHeadset(_) => "Couldn't move the headset",
            Self::ShareWifi => "Couldn't share the Wi-Fi password",
            Self::RequestWifi => "Couldn't get the Wi-Fi password",
            Self::LiveAction => "The activity didn't respond",
        }
    }

    /// The toast when it worked, for actions whose effect is not on screen.
    #[must_use]
    pub const fn success(self) -> Option<&'static str> {
        match self {
            Self::ShareWifi => Some("Wi-Fi password sent"),
            Self::RequestWifi => Some("Network saved on this computer"),
            Self::MoveHeadset(HeadsetOwner::Computer) => Some("Headset moved to this computer"),
            Self::MoveHeadset(HeadsetOwner::Phone) => Some("Headset moved to the phone"),
            _ => None,
        }
    }
}

/// What crownlink told the window.
#[derive(Debug, Clone, PartialEq)]
pub enum LinkEvent {
    /// Whether crownlink is running; the link keeps retrying while it is not.
    Available(bool),
    /// The paired phones and tablets, after any change.
    Phones(Vec<Phone>),
    Call {
        device: DeviceKey,
        report: CallReport,
    },
    /// Every call the phone itself reports, as read rather than as pushed.
    Calls {
        device: DeviceKey,
        reports: Vec<CallReport>,
    },
    /// The device disconnected, was unpaired or may no longer share
    /// `service`: what it published for it is not true any more.
    Withdrawn {
        device: DeviceKey,
        service: Service,
    },
    Collections {
        device: DeviceKey,
        calls: Option<CallCounts>,
        contacts: Option<ContactCounts>,
    },
    Focus {
        device: DeviceKey,
        focus: Option<Focus>,
    },
    Activities {
        device: DeviceKey,
        activities: Vec<LiveActivity>,
    },
    PhoneHeadsets {
        device: DeviceKey,
        headsets: Option<Vec<Headset>>,
    },
    ComputerHeadsets(Vec<Headset>),
    Recents {
        device: DeviceKey,
        cursor: Option<String>,
        page: Result<Page<RecentCall>, String>,
    },
    Voicemails {
        device: DeviceKey,
        cursor: Option<String>,
        page: Result<Page<Voicemail>, String>,
    },
    Contacts {
        device: DeviceKey,
        cursor: Option<String>,
        page: Result<Page<Contact>, String>,
    },
    Blob {
        device: DeviceKey,
        blob: BlobUse,
        key: String,
        file: Result<PathBuf, String>,
    },
    Location {
        device: DeviceKey,
        location: Result<Location, String>,
    },
    CaptureStarted {
        device: DeviceKey,
        kind: CaptureKind,
        capture: Result<u32, String>,
    },
    CaptureFinished {
        capture: u32,
        outcome: CaptureOutcome,
    },
    /// A stream could not start or stopped on its own.
    ServiceFailed {
        device: DeviceKey,
        service: Service,
        reason: String,
    },
    Done {
        action: Action,
        result: Result<(), String>,
    },
}
