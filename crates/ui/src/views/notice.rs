//! A centered notice for a page with nothing to show: a glyph, a headline, a
//! line of help and at most one action.

use crownui::{
    kit::{ButtonOptions, ButtonVariant, button, icon_muted, spinner, use_theme},
    prelude::{AnyView, Listeners, Styled, View, component, text, vstack},
};

use crate::{util::theme::tint, views::metrics::HEADLINE_SIZE};

const GLYPH_SIZE: f32 = 40.0;
const BODY_WIDTH: f32 = 380.0;

/// A labelled button under the notice.
pub struct NoticeAction {
    pub label: &'static str,
    pub run: Box<dyn Fn(&mut crownui::prelude::Cx)>,
}

pub fn notice(
    glyph: &'static str,
    headline: String,
    body: String,
    action: Option<NoticeAction>,
) -> impl View {
    component(move |cx| {
        let theme = use_theme(cx);
        let action = action.map(|action| {
            button(action.label)
                .variant(ButtonVariant::Secondary)
                .on_click(move |cx, _| (action.run)(cx))
                .mt(6.0)
        });
        vstack((
            icon_muted(glyph).size(GLYPH_SIZE).mb(6.0),
            text(headline)
                .text_size(HEADLINE_SIZE - 5.0)
                .font_semibold()
                .text_center()
                .text_color(tint(theme, |theme| theme.text.primary)),
            text(body)
                .text_center()
                .max_w(BODY_WIDTH)
                .leading(1.4)
                .text_color(tint(theme, |theme| theme.text.muted)),
            action,
        ))
        .items_center()
        .justify_center()
        .gap(8.0)
        .p(24.0)
        .flex_1()
        .w_full()
    })
}

/// A spinner over a line saying what is awaited.
pub fn waiting(message: String) -> AnyView {
    component(move |cx| {
        let theme = use_theme(cx);
        vstack((
            spinner().size(22.0),
            text(message.clone()).text_color(tint(theme, |theme| theme.text.muted)),
        ))
        .items_center()
        .justify_center()
        .gap(12.0)
        .flex_1()
        .w_full()
    })
    .boxed()
}
