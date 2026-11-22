//! Loading the selected phone's collections: the first page whenever the
//! phone's revision for it moves, the next as the list nears its end.

use crownos_myphone_core::{
    bridge::link::{Collection, LinkCommand},
    model::device::DeviceKey,
    store::paged::{Keyed, LoadState},
};
use crownui::prelude::{Cx, Runtime, ScrollHandle};

use crate::state::{Listing, Rows, Store};

/// Rows left below the view when the next page is asked for.
const LOOKAHEAD_ROWS: usize = 20;

pub fn follow_collections(cx: &mut Cx, store: Store) {
    let call_log = cx.memo(move |runtime| {
        let revision = store
            .current
            .with(runtime, |state| state.calls.map(|calls| calls.call_log_revision));
        (store.selected.get(runtime), revision)
    });
    cx.effect(move |runtime| {
        let (device, revision) = call_log.get(runtime);
        runtime.untrack(|runtime| {
            refresh(runtime, store, store.recents, Collection::Recents, device, revision);
        });
    });
    let voicemail = cx.memo(move |runtime| {
        let revision = store.current.with(runtime, |state| {
            state.calls.map(|calls| calls.voicemail_revision)
        });
        (store.selected.get(runtime), revision)
    });
    cx.effect(move |runtime| {
        let (device, revision) = voicemail.get(runtime);
        runtime.untrack(|runtime| {
            refresh(runtime, store, store.voicemails, Collection::Voicemail, device, revision);
        });
    });
    let contacts = cx.memo(move |runtime| {
        let revision = store
            .current
            .with(runtime, |state| state.contacts.map(|contacts| contacts.revision));
        (store.selected.get(runtime), revision)
    });
    cx.effect(move |runtime| {
        let (device, revision) = contacts.get(runtime);
        runtime.untrack(|runtime| sync_contacts(runtime, store, device, revision, false));
    });
    follow_scroll(cx, store, store.recents, store.recent_rows, store.recents_scroll, Collection::Recents);
    follow_scroll(
        cx,
        store,
        store.voicemails,
        store.voicemail_rows,
        store.voicemails_scroll,
        Collection::Voicemail,
    );
}

/// Asks for the first page of `collection` again, or forgets it when the
/// phone no longer shares it.
fn refresh<T: Keyed>(
    runtime: &mut Runtime,
    store: Store,
    listing: Listing<T>,
    collection: Collection,
    device: Option<DeviceKey>,
    revision: Option<u64>,
) {
    let (Some(device), Some(_)) = (device, revision) else {
        listing.edit(runtime, |pages| pages.clear());
        return;
    };
    if let Some(cursor) = listing.edit(runtime, |pages| pages.begin(false)) {
        store.send(
            runtime,
            LinkCommand::Load {
                device,
                collection,
                cursor,
            },
        );
    }
}

/// Starts a contacts sync for `revision`, or a fresh one when `forced`.
pub fn sync_contacts(
    runtime: &mut Runtime,
    store: Store,
    device: Option<DeviceKey>,
    revision: Option<u64>,
    forced: bool,
) {
    let (Some(device), Some(revision)) = (device, revision) else {
        store.directory.update(runtime, |directory| directory.clear());
        store.directory_revision.update(runtime, |count| *count += 1);
        return;
    };
    let begun = store
        .directory
        .update(runtime, |directory| directory.begin(revision, forced));
    store.directory_revision.update(runtime, |count| *count += 1);
    if begun {
        store.send(
            runtime,
            LinkCommand::Load {
                device,
                collection: Collection::Contacts,
                cursor: None,
            },
        );
    }
}

/// Asks for the next page once fewer than [`LOOKAHEAD_ROWS`] rows are left
/// below the view.
fn follow_scroll<T: Keyed, R: Copy + 'static>(
    cx: &mut Cx,
    store: Store,
    listing: Listing<T>,
    rows: Rows<R>,
    scroll: ScrollHandle,
    collection: Collection,
) {
    cx.effect(move |runtime| {
        let end = scroll.visible_range(runtime).end;
        let count = rows.count.get(runtime);
        listing.revision.get(runtime);
        if end + LOOKAHEAD_ROWS < count {
            return;
        }
        runtime.untrack(|runtime| more(runtime, store, listing, collection));
    });
}

/// Asks for the page after the last one held of `collection`.
pub fn more<T: Keyed>(
    runtime: &mut Runtime,
    store: Store,
    listing: Listing<T>,
    collection: Collection,
) {
    let Some(device) = store.selected.get(runtime) else {
        return;
    };
    let ready = listing.pages.with(runtime, |pages| {
        pages.is_loaded() && pages.has_more() && *pages.state() == LoadState::Idle
    });
    if !ready {
        return;
    }
    if let Some(cursor) = listing.edit(runtime, |pages| pages.begin(true)) {
        store.send(
            runtime,
            LinkCommand::Load {
                device,
                collection,
                cursor,
            },
        );
    }
}

/// Asks for the first page again after a failure.
pub fn retry<T: Keyed>(
    runtime: &mut Runtime,
    store: Store,
    listing: Listing<T>,
    collection: Collection,
) {
    let device = store.selected.get(runtime);
    refresh(runtime, store, listing, collection, device, Some(0));
}
