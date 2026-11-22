//! Which phone the window shows, and what it keeps for each phone.

use crownos_myphone_core::model::device::DeviceKey;
use crownui::prelude::Cx;

use crate::{
    app::photos,
    state::{CaptureState, Listening, Locating, PhoneState, Store},
};

/// Keeps a listed phone selected: the one chosen, else the first connected,
/// else the first.
pub fn follow_phones(cx: &mut Cx, store: Store) {
    let selected = store.selected.get(cx);
    let choice = store.phones.with(cx, |phones| {
        let still_listed = selected.filter(|key| phones.iter().any(|phone| phone.key == *key));
        still_listed
            .or_else(|| {
                phones
                    .iter()
                    .find(|phone| phone.connected)
                    .map(|phone| phone.key)
            })
            .or_else(|| phones.first().map(|phone| phone.key))
    });
    if choice != selected {
        select(cx, store, choice);
    }
}

/// Shows `key`'s phone, forgetting what was loaded for the last one.
pub fn select(cx: &mut Cx, store: Store, key: Option<DeviceKey>) {
    store.selected.set(cx, key);
    let state = key
        .and_then(|key| store.states.with(cx, |states| states.get(&key).cloned()))
        .unwrap_or_default();
    store.current.set(cx, state);
    store.recents.edit(cx, |pages| pages.clear());
    store.voicemails.edit(cx, |pages| pages.clear());
    store.directory.update(cx, |directory| directory.clear());
    store.directory_revision.update(cx, |revision| *revision += 1);
    photos::forget(cx, store);
    store.chosen_contact.set(cx, None);
    store.chosen_voicemail.set(cx, None);
    store.listening.set(cx, Listening::Idle);
    store.locating.set(cx, Locating::Idle);
    store.ringing.set(cx, false);
    store.capture.set(cx, CaptureState::Idle);
    store.audio_stream.set(cx, None);
}

/// Changes what `device` publishes, and the window when it is the one shown.
pub fn edit_phone(cx: &mut Cx, store: Store, device: DeviceKey, edit: impl FnOnce(&mut PhoneState)) {
    let state = store.states.update(cx, |states| {
        let state = states.entry(device).or_default();
        edit(state);
        state.clone()
    });
    if store.selected.get(cx) == Some(device) {
        store.current.set(cx, state);
    }
}
