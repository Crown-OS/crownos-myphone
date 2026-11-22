use crownos_myphone_core::store::paged::Paged;
use crownui::prelude::{Cx, Runtime, Signal, Store as Cell};

/// A paged collection in a cell and the revision views redraw on.
pub struct Listing<T: 'static> {
    pub pages: Cell<Paged<T>>,
    pub revision: Signal<u64>,
}

impl<T> Clone for Listing<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Listing<T> {}

impl<T: 'static> Listing<T> {
    pub fn new(cx: &mut Cx) -> Self {
        Self {
            pages: cx.store(Paged::default()),
            revision: cx.signal(0),
        }
    }

    /// Changes the pages and redraws what shows them.
    pub fn edit<R>(self, runtime: &mut Runtime, edit: impl FnOnce(&mut Paged<T>) -> R) -> R {
        let result = self.pages.update(runtime, edit);
        self.revision.update(runtime, |revision| *revision += 1);
        result
    }
}

/// What a lazy list shows: rows derived from a collection, their count and
/// the revision that rebuilds the rows in view.
pub struct Rows<R: 'static> {
    pub rows: Cell<Vec<R>>,
    pub count: Signal<usize>,
    pub revision: Signal<u64>,
}

impl<R> Clone for Rows<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Rows<R> {}

impl<R: Copy + 'static> Rows<R> {
    pub fn new(cx: &mut Cx) -> Self {
        Self {
            rows: cx.store(Vec::new()),
            count: cx.signal(0),
            revision: cx.signal(0),
        }
    }

    pub fn publish(self, runtime: &mut Runtime, rows: Vec<R>) {
        let count = rows.len();
        self.rows.update(runtime, |held| *held = rows);
        self.count.set(runtime, count);
        self.revision.update(runtime, |revision| *revision += 1);
    }

    pub fn get(self, runtime: &mut Runtime, index: usize) -> Option<R> {
        self.rows.with(runtime, |rows| rows.get(index).copied())
    }
}
