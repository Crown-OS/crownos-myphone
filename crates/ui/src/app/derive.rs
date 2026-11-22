//! The rows each list shows, recomputed when its collection, the search or
//! a filter changes.

use crownos_myphone_core::store::{
    recents::recent_rows,
    search::{matches_contact, matches_voicemail},
};
use crownui::prelude::Cx;

use crate::state::Store;

pub fn derive_rows(cx: &mut Cx, store: Store) {
    cx.effect(move |runtime| {
        store.recents.revision.get(runtime);
        let filter = store.recents_filter(runtime);
        let query = store.query.get(runtime);
        let rows = store
            .recents
            .pages
            .with(runtime, |pages| recent_rows(pages.items(), filter, &query));
        store.recent_rows.publish(runtime, rows);
    });
    cx.effect(move |runtime| {
        store.voicemails.revision.get(runtime);
        let query = store.query.get(runtime);
        let rows = store.voicemails.pages.with(runtime, |pages| {
            matching(pages.items(), |voicemail| matches_voicemail(voicemail, &query))
        });
        store.voicemail_rows.publish(runtime, rows);
    });
    cx.effect(move |runtime| {
        store.directory_revision.get(runtime);
        let query = store.query.get(runtime);
        let rows = store.directory.with(runtime, |directory| {
            matching(directory.contacts(), |contact| matches_contact(contact, &query))
        });
        store.contact_rows.publish(runtime, rows);
    });
}

fn matching<T>(items: &[T], matches: impl Fn(&T) -> bool) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches(item))
        .map(|(index, _)| index)
        .collect()
}
