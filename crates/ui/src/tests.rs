use std::cell::RefCell;
use std::rc::Rc;

use crowntest::{Role, TestApp, role};
use crownui::kit::{Theme, provide_theme};
use crownui::prelude::{component, hstack, text};

use crate::views::list_row::list_row;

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
