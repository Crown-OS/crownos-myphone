use std::cell::RefCell;
use std::rc::Rc;

use crowntest::{Role, TestApp, role};
use crownui::kit::{Theme, provide_theme};
use crownui::prelude::{component, hstack, text};

use crate::views::list_row::list_row;

#[test]
fn toggling_a_row_restores_its_hover_background() {
    let mut app = TestApp::with_size(
        component(|cx| {
            provide_theme(cx, Theme::light());
            let selected = cx.signal(false);
            list_row(
                cx,
                "Contact".into(),
                (text("Contact"),),
                move |runtime| selected.get(runtime),
                move |cx| selected.update(cx, |value| *value = !*value),
            )
        }),
        240.0,
        48.0,
    );
    let row = || role(Role::ListItem).name("Contact");
    let idle = app.settle().frame_snapshot();
    let hovered = app.hover(row()).settle().frame_snapshot();
    assert_ne!(hovered, idle);
    let selected = app.click(row()).settle().frame_snapshot();
    assert_ne!(selected, hovered);
    assert_ne!(selected, idle);
    assert_eq!(app.click(row()).settle().frame_snapshot(), hovered);
}

#[test]
fn clicking_a_list_row_calls_only_its_own_action() {
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&clicks);
    let mut app = TestApp::with_size(
        component(move |cx| {
            provide_theme(cx, Theme::light());
            let first = Rc::clone(&recorded);
            let second = Rc::clone(&recorded);
            hstack((
                list_row(
                    cx,
                    "First".into(),
                    (text("First"),),
                    |_| true,
                    move |_| first.borrow_mut().push(1),
                ),
                list_row(
                    cx,
                    "Second".into(),
                    (text("Second"),),
                    |_| false,
                    move |_| second.borrow_mut().push(2),
                ),
            ))
        }),
        360.0,
        56.0,
    );
    app.settle();
    assert!(clicks.borrow().is_empty());
    app.click(role(Role::ListItem).name("Second"));
    app.settle();
    assert_eq!(clicks.borrow().as_slice(), [2]);
    app.click(role(Role::ListItem).name("First"));
    app.settle();
    assert_eq!(clicks.borrow().as_slice(), [2, 1]);
}

#[test]
fn phone_status_follows_revocation_disconnection_and_recovery() {
    use crate::{app::link_events::finish_link, shell, state::Store};
    use crownos_myphone_core::{
        bridge::link::LinkEvent,
        model::device::{BatteryLevel, DeviceClass, DeviceKey, Phone, Service, Services},
        util::clock::LocalClock,
    };

    let mounted = Rc::new(std::cell::Cell::new(None));
    let handle = Rc::clone(&mounted);
    let mut app = TestApp::with_size(
        component(move |cx| {
            provide_theme(cx, Theme::light());
            let store = Store::new(cx, LocalClock::now());
            handle.set(Some(store));
            shell(store)
        }),
        540.0,
        720.0,
    );
    app.settle();
    let Some(store) = mounted.get() else {
        panic!("phone window did not mount")
    };
    let mut phone = Phone {
        key: DeviceKey([1; 32]),
        name: "Test phone".into(),
        class: DeviceClass::Phone,
        connected: true,
        battery: Some(BatteryLevel {
            percent: 54,
            charging: false,
        }),
        allowed: Services::NONE.with(Service::Calls),
        running: Services::NONE.with(Service::Calls),
    };
    let mut show = |events| {
        finish_link(app.ui().cx(), store, events);
        app.advance_ms(20).settle().semantics_snapshot()
    };
    let connected = show(vec![
        LinkEvent::Available(true),
        LinkEvent::Phones(vec![phone.clone()]),
    ]);
    assert!(
        connected.contains("54%") && connected.contains("Active"),
        "{connected}"
    );
    phone.allowed = Services::NONE;
    phone.running = Services::NONE;
    let revoked = show(vec![
        LinkEvent::Phones(vec![phone.clone()]),
        LinkEvent::Withdrawn {
            device: phone.key,
            service: Service::Calls,
        },
    ]);
    assert!(!revoked.contains("Active"));
    phone.connected = false;
    phone.battery = None;
    let offline = show(vec![LinkEvent::Phones(vec![phone])]);
    assert!(offline.contains("Offline") && !offline.contains("54%"));
    let stopped = show(vec![LinkEvent::Phones(vec![]), LinkEvent::Available(false)]);
    assert!(stopped.contains("unavailable") && !stopped.contains("Test phone"));
    let restarted = show(vec![LinkEvent::Available(true), LinkEvent::Phones(vec![])]);
    assert!(restarted.contains("No phone is paired"));
}
