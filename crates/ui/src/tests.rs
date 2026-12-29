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
