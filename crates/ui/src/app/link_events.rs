//! The link worker's answers and crownlink's events, applied to the store.

use std::path::PathBuf;

use crownos_myphone_core::{
    bridge::{
        link::{Action, BlobUse, Collection, LinkCommand, LinkEvent, Stream},
        system::SystemCommand,
    },
    model::{
        call::LiveCall,
        capture::CaptureOutcome,
        contact::Contact,
        device::{DeviceKey, Service},
        page::Page,
    },
};
use crownui::prelude::Cx;

use crate::{
    app::{
        notify::{confirm, warn},
        photos,
        selection::{edit_phone, follow_phones},
    },
    state::{CaptureState, Listening, Locating, Store},
};

pub fn finish_link(cx: &mut Cx, store: Store, events: Vec<LinkEvent>) {
    for event in events {
        apply(cx, store, event);
    }
}

fn apply(cx: &mut Cx, store: Store, event: LinkEvent) {
    match event {
        LinkEvent::Available(available) => store.available.set(cx, Some(available)),
        LinkEvent::Phones(phones) => {
            store.phones.set(cx, phones);
            follow_phones(cx, store);
        }
        LinkEvent::Call { device, report } => {
            edit_phone(cx, store, device, |state| {
                LiveCall::follow(&mut state.call, &report)
            });
        }
        LinkEvent::Calls { device, reports } => {
            edit_phone(cx, store, device, |state| {
                LiveCall::settle(&mut state.call, &reports)
            });
        }
        LinkEvent::Withdrawn { device, service } => withdrawn(cx, store, device, service),
        LinkEvent::Collections {
            device,
            calls,
            contacts,
        } => edit_phone(cx, store, device, |state| {
            state.calls = calls;
            state.contacts = contacts;
        }),
        LinkEvent::Focus { device, focus } => {
            edit_phone(cx, store, device, |state| state.focus = focus);
        }
        LinkEvent::Activities { device, activities } => {
            edit_phone(cx, store, device, |state| state.activities = activities);
        }
        LinkEvent::PhoneHeadsets { device, headsets } => {
            edit_phone(cx, store, device, |state| state.headsets = headsets);
        }
        LinkEvent::ComputerHeadsets(headsets) => store.computer_headsets.set(cx, headsets),
        LinkEvent::Recents {
            device,
            cursor,
            page,
        } => {
            if is_shown(cx, store, device) {
                store.recents.edit(cx, |pages| match page {
                    Ok(page) => pages.accept(cursor.as_deref(), page),
                    Err(reason) => pages.fail(reason),
                });
            }
        }
        LinkEvent::Voicemails {
            device,
            cursor,
            page,
        } => {
            if is_shown(cx, store, device) {
                store.voicemails.edit(cx, |pages| match page {
                    Ok(page) => pages.accept(cursor.as_deref(), page),
                    Err(reason) => pages.fail(reason),
                });
            }
        }
        LinkEvent::Contacts { device, page, .. } => {
            if is_shown(cx, store, device) {
                contacts_page(cx, store, device, page);
            }
        }
        LinkEvent::Blob {
            device,
            blob,
            key,
            file,
        } => {
            if is_shown(cx, store, device) {
                match blob {
                    BlobUse::ContactPhoto => photos::received(cx, store, key, file),
                    BlobUse::VoicemailAudio => voicemail_audio(cx, store, &key, file),
                }
            }
        }
        LinkEvent::Location { device, location } => {
            if is_shown(cx, store, device) {
                let located = match location {
                    Ok(location) => Locating::Found(location),
                    Err(reason) => Locating::Failed(reason),
                };
                store.locating.set(cx, located);
            }
        }
        LinkEvent::CaptureStarted {
            device,
            kind,
            capture,
        } => {
            if is_shown(cx, store, device) {
                let state = match capture {
                    Ok(capture) => CaptureState::Waiting { capture, kind },
                    Err(reason) => CaptureState::Finished {
                        kind,
                        outcome: CaptureOutcome::Failed(reason),
                    },
                };
                store.capture.set(cx, state);
            }
        }
        LinkEvent::CaptureFinished { capture, outcome } => {
            let waiting = store.capture.with(cx, |state| match state {
                CaptureState::Waiting {
                    capture: held,
                    kind,
                } if *held == capture => Some(*kind),
                _ => None,
            });
            if let Some(kind) = waiting {
                store
                    .capture
                    .set(cx, CaptureState::Finished { kind, outcome });
            }
        }
        LinkEvent::ServiceFailed {
            device,
            service,
            reason,
        } => {
            if is_shown(cx, store, device) {
                warn(cx, store, service.title(), &reason);
            }
        }
        LinkEvent::Done { action, result } => done(cx, store, action, result),
    }
}

fn is_shown(cx: &mut Cx, store: Store, device: DeviceKey) -> bool {
    store.selected.get(cx) == Some(device)
}

fn withdrawn(cx: &mut Cx, store: Store, device: DeviceKey, service: Service) {
    edit_phone(cx, store, device, |state| state.withdraw(service));
    if is_shown(cx, store, device) {
        match service {
            Service::FindMy => {
                store.ringing.set(cx, false);
                store.locating.set(cx, Locating::Idle);
            }
            Service::AudioHandoff => store.audio_stream.set(cx, None),
            _ => {}
        }
    }
}

fn contacts_page(
    cx: &mut Cx,
    store: Store,
    device: DeviceKey,
    page: Result<Page<Contact>, String>,
) {
    let next = store.directory.update(cx, |directory| match page {
        Ok(page) => directory.accept(page),
        Err(reason) => {
            directory.fail(reason);
            None
        }
    });
    store
        .directory_revision
        .update(cx, |revision| *revision += 1);
    if let Some(cursor) = next {
        store.send(
            cx,
            LinkCommand::Load {
                device,
                collection: Collection::Contacts,
                cursor: Some(cursor),
            },
        );
    }
}

fn voicemail_audio(cx: &mut Cx, store: Store, key: &str, file: Result<PathBuf, String>) {
    let fetching = store.listening.with(cx, |listening| match listening {
        Listening::Fetching(id) => Some(id.clone()),
        _ => None,
    });
    let Some(id) = fetching else {
        return;
    };
    let wanted = store.voicemails.pages.with(cx, |pages| {
        pages
            .items()
            .iter()
            .any(|voicemail| voicemail.id == id && voicemail.audio_key.as_deref() == Some(key))
    });
    if !wanted {
        return;
    }
    match file {
        Ok(path) => {
            store.listening.set(cx, Listening::Playing(id));
            store.tell_system(cx, SystemCommand::Play(path));
        }
        Err(reason) => {
            store.listening.set(cx, Listening::Idle);
            warn(cx, store, "Couldn't get the voicemail", &reason);
        }
    }
}

fn done(cx: &mut Cx, store: Store, action: Action, result: Result<(), String>) {
    store.waiting.update(cx, |waiting| {
        if let Some(position) = waiting.iter().position(|held| *held == action) {
            waiting.remove(position);
        }
    });
    match (action, result) {
        (Action::Ring, Ok(())) => store.ringing.set(cx, true),
        (Action::StopRinging, Ok(())) => store.ringing.set(cx, false),
        (Action::Start(stream @ (Stream::AudioHere | Stream::AudioOnPhone)), Ok(())) => {
            store.audio_stream.set(cx, Some(stream));
        }
        (action, Ok(())) => {
            if let Some(message) = action.success() {
                confirm(cx, store, message);
            }
        }
        (action, Err(reason)) => warn(cx, store, action.failure(), &reason),
    }
}
