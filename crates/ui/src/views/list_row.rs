//! A full-width list row: a wash on hover, a stronger one while chosen, and
//! one click action.

use crownui::{
    kit::use_theme,
    prelude::{Cx, Listeners, Role, Runtime, Semantic, Styled, View, ViewSeq, bind, hstack},
};

use crate::util::theme::{hover_wash, selected_wash};

const ROW_RADIUS: f32 = 10.0;
const ROW_PADDING: f32 = 10.0;
const ROW_GAP: f32 = 12.0;

pub fn list_row<C, IsChosen, OnClick>(
    cx: &mut Cx,
    label: String,
    content: C,
    chosen: IsChosen,
    on_click: OnClick,
) -> impl View + use<C, IsChosen, OnClick>
where
    C: ViewSeq,
    IsChosen: Fn(&mut Runtime) -> bool + 'static,
    OnClick: Fn(&mut Cx) + 'static,
{
    let theme = use_theme(cx);
    let hovered = cx.signal(false);
    hstack(content)
        .items_center()
        .gap(ROW_GAP)
        .px(ROW_PADDING)
        .h_full()
        .w_full()
        .rounded(ROW_RADIUS)
        .bg(bind(move |runtime: &mut Runtime| {
            let chosen = chosen(runtime);
            let hovered = hovered.get(runtime);
            theme.with(runtime, |theme| match (chosen, hovered) {
                (true, _) => selected_wash(theme),
                (false, true) => hover_wash(theme),
                (false, false) => crownui::prelude::TRANSPARENT,
            })
        }))
        .role(Role::ListItem)
        .label(label)
        .on_pointer_enter(move |cx, _| hovered.set(cx, true))
        .on_pointer_leave(move |cx, _| hovered.set(cx, false))
        .on_click(move |cx, _| on_click(cx))
}
