//! Everything the window shows, as one `Copy` handle of signals and untracked
//! cells. Collections live in cells and are read by index; views redraw when
//! the revision beside them moves, so no call or contact is cloned per row.

mod listing;
mod page;
mod phone_state;
mod photos;

use std::collections::HashMap;

use crownos_myphone_core::{
    bridge::{
        link::{Action, LinkCommand, Stream},
        system::SystemCommand,
    },
    model::{
        call::RecentCall,
        capture::{CaptureKind, CaptureOutcome},
        device::{DeviceKey, Phone},
        headset::Headset,
        location::Location,
        time::UnixMillis,
        voicemail::Voicemail,
    },
    store::{directory::Directory, recents::RecentRow, recents::RecentsFilter},
    util::clock::LocalClock,
};
use crownui::{
    kit::{Toasts, provide_toasts},
    prelude::{Cx, Runtime, ScrollHandle, Signal, Store as Cell},
};
use tokio::sync::mpsc::UnboundedSender;

pub use listing::{Listing, Rows};
pub use page::Page;
pub use phone_state::PhoneState;
pub use photos::{Photo, Photos};

#[derive(Debug, Clone, PartialEq)]
pub enum Locating {
    Idle,
    Waiting,
    Found(Location),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureState {
    Idle,
    Starting(CaptureKind),
    Waiting { capture: u32, kind: CaptureKind },
    Finished { kind: CaptureKind, outcome: CaptureOutcome },
}

/// The voicemail being fetched or played.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listening {
    Idle,
    Fetching(String),
    Playing(String),
}

#[derive(Clone, Copy)]
pub struct Store {
    pub link: Cell<Option<UnboundedSender<LinkCommand>>>,
    pub system: Cell<Option<UnboundedSender<SystemCommand>>>,
    /// Ticks once a second, for call timers and activity clocks.
    pub now: Signal<UnixMillis>,
    /// Day boundaries for date labels; moves once a minute.
    pub clock: Signal<LocalClock>,
    /// `None` until the link said whether crownlink runs.
    pub available: Signal<Option<bool>>,
    pub phones: Signal<Vec<Phone>>,
    pub selected: Signal<Option<DeviceKey>>,
    pub states: Cell<HashMap<DeviceKey, PhoneState>>,
    /// What the selected phone publishes.
    pub current: Signal<PhoneState>,
    pub page: Signal<Page>,
    pub query: Signal<String>,
    pub recents: Listing<RecentCall>,
    pub recent_rows: Rows<RecentRow>,
    pub recents_filter: Signal<usize>,
    pub recents_scroll: ScrollHandle,
    pub voicemails: Listing<Voicemail>,
    pub voicemail_rows: Rows<usize>,
    pub voicemails_scroll: ScrollHandle,
    pub chosen_voicemail: Signal<Option<String>>,
    pub listening: Signal<Listening>,
    pub directory: Cell<Directory>,
    pub directory_revision: Signal<u64>,
    pub contact_rows: Rows<usize>,
    pub chosen_contact: Signal<Option<String>>,
    pub photos: Photos,
    pub keypad: Signal<String>,
    pub locating: Signal<Locating>,
    pub ringing: Signal<bool>,
    pub capture: Signal<CaptureState>,
    pub scan_format: Signal<usize>,
    /// The audio stream this window started last, to know which to stop.
    pub audio_stream: Signal<Option<Stream>>,
    pub computer_headsets: Signal<Vec<Headset>>,
    pub wifi: Signal<Option<String>>,
    pub wifi_wanted: Signal<String>,
    /// Commands sent and not yet answered, so their buttons wait.
    pub waiting: Signal<Vec<Action>>,
    pub toasts: Toasts,
}

impl Store {
    pub fn new(cx: &mut Cx, clock: LocalClock) -> Self {
        Self {
            link: cx.store(None),
            system: cx.store(None),
            now: cx.signal(clock.now),
            clock: cx.signal(clock),
            available: cx.signal(None),
            phones: cx.signal(Vec::new()),
            selected: cx.signal(None),
            states: cx.store(HashMap::new()),
            current: cx.signal(PhoneState::default()),
            page: cx.signal(Page::default()),
            query: cx.signal(String::new()),
            recents: Listing::new(cx),
            recent_rows: Rows::new(cx),
            recents_filter: cx.signal(0),
            recents_scroll: ScrollHandle::new(cx),
            voicemails: Listing::new(cx),
            voicemail_rows: Rows::new(cx),
            voicemails_scroll: ScrollHandle::new(cx),
            chosen_voicemail: cx.signal(None),
            listening: cx.signal(Listening::Idle),
            directory: cx.store(Directory::default()),
            directory_revision: cx.signal(0),
            contact_rows: Rows::new(cx),
            chosen_contact: cx.signal(None),
            photos: Photos::new(cx),
            keypad: cx.signal(String::new()),
            locating: cx.signal(Locating::Idle),
            ringing: cx.signal(false),
            capture: cx.signal(CaptureState::Idle),
            scan_format: cx.signal(0),
            audio_stream: cx.signal(None),
            computer_headsets: cx.signal(Vec::new()),
            wifi: cx.signal(None),
            wifi_wanted: cx.signal(String::new()),
            waiting: cx.signal(Vec::new()),
            toasts: provide_toasts(cx),
        }
    }

    /// Sends `command` to the link worker; dropped when none runs.
    pub fn send(self, runtime: &mut Runtime, command: LinkCommand) {
        self.link.with(runtime, |link| {
            if let Some(link) = link {
                link.send(command).ok();
            }
        });
    }

    /// Sends `command` and marks `action` as waiting for its answer.
    pub fn act(self, runtime: &mut Runtime, action: Action, command: LinkCommand) {
        self.waiting.update(runtime, |waiting| waiting.push(action));
        self.send(runtime, command);
    }

    pub fn tell_system(self, runtime: &mut Runtime, command: SystemCommand) {
        self.system.with(runtime, |system| {
            if let Some(system) = system {
                system.send(command).ok();
            }
        });
    }

    /// The selected phone, if it is listed.
    pub fn phone(self, runtime: &mut Runtime) -> Option<Phone> {
        let key = self.selected.get(runtime)?;
        self.phones
            .with(runtime, |phones| phones.iter().find(|phone| phone.key == key).cloned())
    }

    /// The selected phone's name, or "your phone" before one is known.
    pub fn phone_name(self, runtime: &mut Runtime) -> String {
        self.phone(runtime)
            .map_or_else(|| "your phone".to_owned(), |phone| phone.name)
    }

    pub fn is_waiting(self, runtime: &mut Runtime, action: Action) -> bool {
        self.waiting.with(runtime, |waiting| waiting.contains(&action))
    }

    pub fn recents_filter(self, runtime: &mut Runtime) -> RecentsFilter {
        match self.recents_filter.get(runtime) {
            0 => RecentsFilter::All,
            _ => RecentsFilter::Missed,
        }
    }
}
