//! What the user's clicks ask of the phone and the desktop.

use std::path::Path;

use crownos_myphone_core::{
    bridge::{
        link::{Action, BlobUse, LinkCommand, Stream},
        system::SystemCommand,
    },
    model::{
        capture::CaptureKind,
        device::{DeviceKey, Service},
        headset::HeadsetOwner,
    },
    util::{
        phone_number::dialable,
        user_dirs::UserDir,
    },
};
use crownui::prelude::Cx;

use crate::{
    app::notify::warn,
    state::{CaptureState, Listening, Locating, Store},
};

/// The selected phone when it is connected; otherwise a toast says why not.
fn reachable(cx: &mut Cx, store: Store) -> Option<DeviceKey> {
    match store.phone(cx) {
        Some(phone) if phone.connected => Some(phone.key),
        Some(phone) => {
            warn(cx, store, &format!("{} is not connected", phone.name), "");
            None
        }
        None => {
            warn(cx, store, "No phone is paired", "pair one in Settings › Cross-device");
            None
        }
    }
}

pub fn dial(cx: &mut Cx, store: Store, number: &str) {
    let number = dialable(number);
    if number.is_empty() {
        return;
    }
    if let Some(device) = reachable(cx, store) {
        store.act(cx, Action::Dial, LinkCommand::Dial { device, number });
    }
}

/// Opens a new message to `number` in Messages.
pub fn message(cx: &mut Cx, store: Store, number: &str) {
    store.tell_system(cx, SystemCommand::Open(format!("sms:{}", dialable(number))));
}

pub fn email(cx: &mut Cx, store: Store, address: &str) {
    store.tell_system(cx, SystemCommand::Open(format!("mailto:{address}")));
}

pub fn open(cx: &mut Cx, store: Store, target: &str) {
    store.tell_system(cx, SystemCommand::Open(target.to_owned()));
}

pub fn open_path(cx: &mut Cx, store: Store, path: &Path) {
    store.tell_system(cx, SystemCommand::Open(path.display().to_string()));
}

/// Answers, declines or ends the call the phone is in.
pub fn handle_call(cx: &mut Cx, store: Store, action: Action) {
    let Some(call_id) = store
        .current
        .with(cx, |state| state.call.as_ref().map(|call| call.id().to_owned()))
    else {
        return;
    };
    let command = match action {
        Action::Answer => LinkCommand::Answer { call_id },
        Action::Decline => LinkCommand::Decline { call_id },
        _ => LinkCommand::HangUp { call_id },
    };
    store.act(cx, action, command);
}

pub fn ring(cx: &mut Cx, store: Store, start: bool) {
    let Some(device) = reachable(cx, store) else {
        return;
    };
    if start {
        store.act(cx, Action::Ring, LinkCommand::Ring { device });
    } else {
        store.act(cx, Action::StopRinging, LinkCommand::StopRinging { device });
    }
}

pub fn locate(cx: &mut Cx, store: Store) {
    if let Some(device) = reachable(cx, store) {
        store.locating.set(cx, Locating::Waiting);
        store.send(cx, LinkCommand::Locate { device });
    }
}

pub fn start_stream(cx: &mut Cx, store: Store, stream: Stream) {
    if let Some(device) = reachable(cx, store) {
        store.act(cx, Action::Start(stream), LinkCommand::Start { device, stream });
    }
}

pub fn stop_service(cx: &mut Cx, store: Store, service: Service) {
    if let Some(device) = reachable(cx, store) {
        if service == Service::AudioHandoff {
            store.audio_stream.set(cx, None);
        }
        store.act(cx, Action::Stop(service), LinkCommand::Stop { device, service });
    }
}

pub fn move_headset(cx: &mut Cx, store: Store, address: String, to: HeadsetOwner) {
    if let Some(device) = reachable(cx, store) {
        store.act(
            cx,
            Action::MoveHeadset(to),
            LinkCommand::MoveHeadset {
                device,
                address,
                to,
            },
        );
    }
}

pub fn refresh_headsets(cx: &mut Cx, store: Store) {
    if let Some(device) = reachable(cx, store) {
        store.send(cx, LinkCommand::RefreshHeadsets { device });
    }
}

pub fn share_wifi(cx: &mut Cx, store: Store) {
    let Some(ssid) = store.wifi.get(cx) else {
        return;
    };
    if let Some(device) = reachable(cx, store) {
        store.act(cx, Action::ShareWifi, LinkCommand::ShareWifi { device, ssid });
    }
}

pub fn request_wifi(cx: &mut Cx, store: Store) {
    let ssid = store.wifi_wanted.with(cx, |ssid| ssid.trim().to_owned());
    if ssid.is_empty() {
        return;
    }
    if let Some(device) = reachable(cx, store) {
        store.act(cx, Action::RequestWifi, LinkCommand::RequestWifi { device, ssid });
    }
}

/// Asks the phone to capture into Pictures (photos, sketches) or Documents
/// (scans).
pub fn capture(cx: &mut Cx, store: Store, kind: CaptureKind) {
    let Some(device) = reachable(cx, store) else {
        return;
    };
    let folder = if kind.is_document() {
        UserDir::Documents
    } else {
        UserDir::Pictures
    };
    let Some(folder) = folder.locate() else {
        warn(cx, store, "Couldn't find your home folder", "");
        return;
    };
    store.capture.set(cx, CaptureState::Starting(kind));
    store.send(
        cx,
        LinkCommand::Capture {
            device,
            kind,
            folder,
        },
    );
}

pub fn cancel_capture(cx: &mut Cx, store: Store) {
    let waiting = store.capture.with(cx, |state| match state {
        CaptureState::Waiting { capture, .. } => Some(*capture),
        _ => None,
    });
    if let Some(capture) = waiting {
        store.send(cx, LinkCommand::CancelCapture { capture });
    }
    store.capture.set(cx, CaptureState::Idle);
}

pub fn live_action(cx: &mut Cx, store: Store, activity: String, action: String) {
    if let Some(device) = reachable(cx, store) {
        store.act(
            cx,
            Action::LiveAction,
            LinkCommand::LiveAction {
                device,
                activity,
                action,
            },
        );
    }
}

/// Plays the voicemail `id`, fetching its audio from the phone first; stops
/// it when it is the one playing.
pub fn toggle_voicemail(cx: &mut Cx, store: Store, id: &str) {
    let playing = store
        .listening
        .with(cx, |listening| !matches!(listening, Listening::Idle));
    if playing {
        store.tell_system(cx, SystemCommand::StopPlayback);
        let same = store.listening.with(cx, |listening| match listening {
            Listening::Fetching(held) | Listening::Playing(held) => held == id,
            Listening::Idle => false,
        });
        store.listening.set(cx, Listening::Idle);
        if same {
            return;
        }
    }
    let key = store.voicemails.pages.with(cx, |pages| {
        pages
            .items()
            .iter()
            .find(|voicemail| voicemail.id == id)
            .and_then(|voicemail| voicemail.audio_key.clone())
    });
    let (Some(key), Some(device)) = (key, reachable(cx, store)) else {
        return;
    };
    store.listening.set(cx, Listening::Fetching(id.to_owned()));
    store.send(
        cx,
        LinkCommand::FetchBlob {
            device,
            blob: BlobUse::VoicemailAudio,
            key,
        },
    );
}

pub fn read_wifi(cx: &mut Cx, store: Store) {
    store.tell_system(cx, SystemCommand::ReadWifi);
}
