//! The frame of a continuity page: a headline and a line about the phone
//! over sections, scrolling when taller than the window.

use crownui::{
    kit::use_theme,
    prelude::{Runtime, Styled, View, ViewSeq, bind, component, scroll_view, text, vstack},
};

use crate::{
    state::Store,
    util::theme::tint,
    views::metrics::{HEADLINE_SIZE, PAGE_MAX_WIDTH, PAGE_PADDING},
};

const SECTION_GAP: f32 = 22.0;

/// `sections` under `headline` and `about(phone name)`.
pub fn page_body<C: ViewSeq>(
    store: Store,
    headline: &'static str,
    about: fn(&str) -> String,
    sections: C,
) -> impl View {
    component(move |cx| {
        let theme = use_theme(cx);
        scroll_view(
            vstack((
                vstack((
                    text(headline)
                        .text_size(HEADLINE_SIZE)
                        .font_semibold()
                        .text_color(tint(theme, |theme| theme.text.primary)),
                    text(bind(move |runtime: &mut Runtime| {
                        about(&store.phone_name(runtime))
                    }))
                    .leading(1.4)
                    .text_color(tint(theme, |theme| theme.text.muted)),
                ))
                .gap(6.0),
                sections,
            ))
            .gap(SECTION_GAP)
            .p(PAGE_PADDING)
            .max_w(PAGE_MAX_WIDTH)
            .w_full(),
        )
        .flex_1()
        .min_h(0.0)
        .w_full()
    })
}
