//! The window's clock: a tick a second for call timers and activity clocks,
//! date labels that roll over at midnight, and a nudge for a capture whose
//! answer may have been lost.

use std::time::Duration;

use crownos_myphone_core::{bridge::link::LinkCommand, util::clock::LocalClock};
use crownui::prelude::Cx;

use crate::state::{CaptureState, Store};

const TICK: Duration = Duration::from_secs(1);
const MINUTE_MS: u64 = 60_000;
/// How often a capture still waiting is asked about.
const CAPTURE_CHECK_TICKS: u64 = 10;

pub fn start_ticker(cx: &mut Cx, store: Store) {
    tick(cx, store, 0);
}

fn tick(cx: &mut Cx, store: Store, count: u64) {
    cx.spawn(tokio::time::sleep(TICK), move |cx, ()| {
        let clock = LocalClock::now();
        let minute_moved = store
            .clock
            .try_get(cx)
            .is_some_and(|held| held.now.0 / MINUTE_MS != clock.now.0 / MINUTE_MS);
        if !store.now.try_set(cx, clock.now) {
            return;
        }
        if minute_moved {
            store.clock.set(cx, clock);
        }
        if count % CAPTURE_CHECK_TICKS == 0 {
            check_capture(cx, store);
        }
        tick(cx, store, count + 1);
    });
}

fn check_capture(cx: &mut Cx, store: Store) {
    let waiting = store.capture.with(cx, |state| match state {
        CaptureState::Waiting { capture, .. } => Some(*capture),
        _ => None,
    });
    if let Some(capture) = waiting {
        store.send(cx, LinkCommand::CheckCapture { capture });
    }
}
