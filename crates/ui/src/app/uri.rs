use crownos_myphone_core::uri::tel_uri::number_from_uri;
use crownui::prelude::Cx;

use crate::{
    app::notify::warn,
    state::{Page, Store},
};

/// A `tel:` link opens the keypad with its number; the call waits for Call.
pub fn open_uri(cx: &mut Cx, store: Store, uri: &str) {
    match number_from_uri(uri) {
        Ok(number) => {
            store.keypad.set(cx, number);
            store.page.set(cx, Page::Keypad);
        }
        Err(error) => warn(cx, store, "Couldn't open the link", &error.to_string()),
    }
}
