//! What stands between a page and its content: CrownLink not running, no
//! phone, a phone away, or a feature this computer or the phone keeps off.

use crownos_myphone_core::model::device::Service;
use crownui::{
    kit::icons,
    prelude::{AnyView, Cx, Runtime, Styled, View, keyed},
};

use crate::{
    state::{PhoneState, Store},
    views::notice::{notice, waiting},
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Gate {
    Connecting,
    NoCrownLink,
    NoPhone,
    Away(String),
    Off(String),
    NotShared(String),
    Open,
}

fn gate(
    runtime: &mut Runtime,
    store: Store,
    service: Service,
    shared: fn(&PhoneState) -> bool,
) -> Gate {
    match store.available.get(runtime) {
        None => return Gate::Connecting,
        Some(false) => return Gate::NoCrownLink,
        Some(true) => {}
    }
    let Some(phone) = store.phone(runtime) else {
        return Gate::NoPhone;
    };
    if !phone.connected {
        return Gate::Away(phone.name);
    }
    if !phone.allows(service) {
        return Gate::Off(phone.name);
    }
    if !store.current.with(runtime, shared) {
        return Gate::NotShared(phone.name);
    }
    Gate::Open
}

/// Nothing a phone has to publish first.
pub fn always(_: &PhoneState) -> bool {
    true
}

/// `content` once `service` can be used with the selected phone, a notice
/// saying what is missing until then.
pub fn gated<V: View>(
    store: Store,
    service: Service,
    shared: fn(&PhoneState) -> bool,
    mut content: impl FnMut(&mut Cx) -> V + 'static,
) -> impl View {
    keyed(
        move |runtime: &mut Runtime| gate(runtime, store, service, shared),
        move |cx, gate| -> AnyView {
            let title = service.title();
            match gate {
                Gate::Open => content(cx).boxed(),
                Gate::Connecting => waiting("Connecting to CrownLink…".to_owned()),
                Gate::NoCrownLink => notice(
                    icons::PHONE_OFF,
                    "CrownLink isn't running".to_owned(),
                    "Start CrownLink to use your phone from this computer.".to_owned(),
                    None,
                )
                .boxed(),
                Gate::NoPhone => notice(
                    icons::SMARTPHONE,
                    "No phone is paired".to_owned(),
                    "Pair your phone in Settings › Cross-device, with CrownLink open on it."
                        .to_owned(),
                    None,
                )
                .boxed(),
                Gate::Away(name) => notice(
                    icons::SMARTPHONE,
                    format!("{name} isn't connected"),
                    "Bring it nearby with CrownLink open, or connect it with a USB cable."
                        .to_owned(),
                    None,
                )
                .boxed(),
                Gate::Off(name) => notice(
                    icons::SMARTPHONE,
                    format!("{title} is off for {name}"),
                    format!("Turn on {title} for {name} in Settings › Cross-device."),
                    None,
                )
                .boxed(),
                Gate::NotShared(name) => notice(
                    icons::SMARTPHONE,
                    format!("{name} isn't sharing {}", title.to_lowercase()),
                    format!("Allow {title} for this computer in CrownLink on {name}."),
                    None,
                )
                .boxed(),
            }
        },
    )
    .flex_1()
    .min_h(0.0)
    .w_full()
}
