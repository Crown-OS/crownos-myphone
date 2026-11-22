//! A round avatar: the contact's photo once the phone handed it over, the
//! initials of the name until then.

use crownos_myphone_core::util::initials::initials;
use crownui::{
    kit::{TEXT_SIZE, use_theme},
    prelude::{AnyView, Runtime, Styled, View, component, cover_image, keyed, text, vstack},
};

use crate::{
    app::photos,
    state::{Photo, Store},
    util::theme::{avatar_wash, tint},
};

const INITIALS_SCALE: f32 = 0.4;

pub fn avatar(store: Store, name: String, photo_key: Option<String>, size: f32) -> impl View {
    component(move |cx| {
        if let Some(key) = &photo_key {
            photos::request(cx, store, key);
        }
        let theme = use_theme(cx);
        let letters = initials(&name);
        keyed(
            move |runtime: &mut Runtime| {
                store.photos.revision.get(runtime);
                photo_key.as_ref().and_then(|key| {
                    store
                        .photos
                        .images
                        .with(runtime, |images| images.get(key).copied())
                })
            },
            move |_cx, photo| -> AnyView {
                match photo {
                    Some(Photo::Ready { image, size: natural }) => {
                        cover_image(image, natural, size / 2.0).size(size).boxed()
                    }
                    _ => vstack(
                        text(letters.clone())
                            .text_size((size * INITIALS_SCALE).max(TEXT_SIZE - 3.0))
                            .font_semibold()
                            .text_color(tint(theme, |theme| theme.accent.end)),
                    )
                    .items_center()
                    .justify_center()
                    .size(size)
                    .shrink(0.0)
                    .rounded(size / 2.0)
                    .bg(tint(theme, avatar_wash))
                    .boxed(),
                }
            },
        )
        .shrink(0.0)
    })
}
