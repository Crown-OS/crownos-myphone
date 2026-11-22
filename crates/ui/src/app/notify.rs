use std::time::Duration;

use crownui::{
    kit::{Toast, icons},
    prelude::Cx,
};

use crate::state::Store;

const WARNING_SECONDS: u64 = 6;

/// A toast saying what failed and why.
pub fn warn(cx: &mut Cx, store: Store, headline: &str, reason: &str) {
    let message = if reason.is_empty() {
        headline.to_owned()
    } else {
        format!("{headline}: {reason}")
    };
    store.toasts.show_with(
        cx,
        Toast::new(message)
            .icon(icons::CIRCLE_ALERT)
            .duration(Duration::from_secs(WARNING_SECONDS)),
    );
}

/// A toast confirming something that happened out of sight.
pub fn confirm(cx: &mut Cx, store: Store, message: &str) {
    store
        .toasts
        .show_with(cx, Toast::new(message).icon(icons::CIRCLE_CHECK));
}
