//! The desktop worker's answers: playback, the Wi-Fi network, failed opens and
//! links forwarded by a second launch.

use crownos_myphone_core::bridge::system::{Playback, SystemEvent};
use crownui::prelude::Cx;

use crate::{
    app::{notify::warn, uri::open_uri},
    state::{Listening, Store},
};

pub fn finish_system(cx: &mut Cx, store: Store, events: Vec<SystemEvent>) {
    for event in events {
        match event {
            SystemEvent::Playback(Playback::Playing(_)) => {}
            SystemEvent::Playback(Playback::Stopped) => store.listening.set(cx, Listening::Idle),
            SystemEvent::Playback(Playback::Failed(reason)) => {
                store.listening.set(cx, Listening::Idle);
                warn(cx, store, "Couldn't play the voicemail", &reason);
            }
            SystemEvent::Wifi(ssid) => store.wifi.set(cx, ssid),
            SystemEvent::OpenFailed(reason) => warn(cx, store, "Couldn't open it", &reason),
            SystemEvent::OpenUri(uri) => open_uri(cx, store, &uri),
        }
    }
}
