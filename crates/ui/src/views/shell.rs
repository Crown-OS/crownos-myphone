//! A read-only view of the phones and services that CrownLink reports.

use crownos_myphone_core::model::device::{Phone, Service};
use crownui::{
    kit::{
        ButtonOptions, ButtonVariant, button, card, icons, title_bar_spacer, use_theme,
        window_controls,
    },
    prelude::{
        AnyView, Listeners, Runtime, Styled, View, component, hstack, keyed, scroll_view, spacer,
        text, vstack,
    },
};

use crate::{
    app::selection::select,
    state::Store,
    util::theme::tint,
    views::{
        metrics::{PAGE_MAX_WIDTH, PAGE_PADDING},
        notice::{notice, waiting},
    },
};

fn connection(phone: &Phone) -> String {
    if !phone.connected {
        return "Offline".into();
    }
    match phone.battery {
        Some(level) if level.charging => format!("Connected · {}% · Charging", level.percent),
        Some(level) => format!("Connected · {}%", level.percent),
        None => "Connected".into(),
    }
}

fn services(phone: Phone) -> impl View {
    component(move |cx| {
        let theme = use_theme(cx);
        let rows = Service::ALL
            .into_iter()
            .map(|service| {
                let status = if !phone.allows(service) {
                    "Off"
                } else if !phone.connected {
                    "Offline"
                } else if phone.is_running(service) {
                    "Active"
                } else {
                    "Allowed"
                };
                hstack((
                    text(service.title()).text_color(tint(theme, |t| t.text.primary)),
                    spacer(),
                    text(status).text_color(tint(theme, |t| t.text.muted)),
                ))
                .w_full()
            })
            .collect::<Vec<_>>();
        vstack((
            text(format!("Services on {}", phone.name))
                .font_semibold()
                .text_color(tint(theme, |t| t.text.primary)),
            card((vstack(rows).p(16.0).gap(12.0).w_full(),)),
        ))
        .gap(10.0)
        .w_full()
    })
}

fn devices(store: Store, phones: Vec<Phone>) -> impl View {
    component(move |cx| {
        let theme = use_theme(cx);
        let rows = phones
            .into_iter()
            .map(|phone| {
                let key = phone.key;
                let status = connection(&phone);
                hstack((
                    button(phone.name)
                        .variant(ButtonVariant::Secondary)
                        .on_click(move |cx, _| {
                            if store.selected.get(cx) != Some(key) {
                                select(cx, store, Some(key));
                            }
                        }),
                    spacer(),
                    text(status).text_color(tint(theme, |t| t.text.muted)),
                ))
                .gap(10.0)
                .items_center()
                .w_full()
            })
            .collect::<Vec<_>>();
        scroll_view(
            vstack((
                vstack(rows).gap(10.0).w_full(),
                keyed(
                    move |runtime: &mut Runtime| store.phone(runtime),
                    |_, phone| vstack((phone.map(services),)).w_full(),
                ),
            ))
            .w_full()
            .max_w(PAGE_MAX_WIDTH)
            .gap(22.0)
            .p(PAGE_PADDING),
        )
        .flex_1()
        .min_h(0.0)
        .w_full()
    })
}

pub fn shell(store: Store) -> impl View {
    component(move |cx| {
        let theme = use_theme(cx);
        let content = keyed(
            move |runtime: &mut Runtime| (store.available.get(runtime), store.phones.get(runtime)),
            move |_, (available, phones)| -> AnyView {
                match available {
                    None => waiting("Connecting to CrownLink…".into()),
                    Some(false) => notice(
                        icons::PHONE_OFF,
                        "CrownLink is unavailable".into(),
                        "Your devices will appear when CrownLink reconnects.".into(),
                        None,
                    )
                    .boxed(),
                    Some(true) if phones.is_empty() => notice(
                        icons::SMARTPHONE,
                        "No phone is paired".into(),
                        "Pair your phone in Settings › Cross-device.".into(),
                        None,
                    )
                    .boxed(),
                    Some(true) => devices(store, phones).boxed(),
                }
            },
        );
        vstack((
            hstack((
                text("My Phone")
                    .font_semibold()
                    .text_color(tint(theme, |t| t.text.primary)),
                title_bar_spacer(),
                window_controls(),
            ))
            .items_center()
            .w_full()
            .p(12.0),
            content,
        ))
        .w_full()
        .h_full()
        .bg(tint(theme, |t| t.surface.bg))
    })
}
