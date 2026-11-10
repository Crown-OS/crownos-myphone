use crate::model::{call::RecentCall, contact::Contact, page::Page, voicemail::Voicemail};

/// Items a page refresh can recognise again.
pub trait Keyed {
    fn key(&self) -> &str;
}

impl Keyed for RecentCall {
    fn key(&self) -> &str {
        &self.id
    }
}

impl Keyed for Voicemail {
    fn key(&self) -> &str {
        &self.id
    }
}

impl Keyed for Contact {
    fn key(&self) -> &str {
        &self.key
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum LoadState {
    #[default]
    Idle,
    Loading,
    Failed(String),
}

/// A newest-first collection loaded a page at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paged<T> {
    items: Vec<T>,
    next: Option<String>,
    loaded: bool,
    state: LoadState,
}

impl<T> Default for Paged<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            next: None,
            loaded: false,
            state: LoadState::Idle,
        }
    }
}

impl<T: Keyed> Paged<T> {
    #[must_use]
    pub fn items(&self) -> &[T] {
        &self.items
    }

    #[must_use]
    pub const fn state(&self) -> &LoadState {
        &self.state
    }

    /// Whether a first page ever arrived.
    #[must_use]
    pub const fn is_loaded(&self) -> bool {
        self.loaded
    }

    #[must_use]
    pub const fn has_more(&self) -> bool {
        self.next.is_some()
    }

    /// Starts loading the first page, or the next one with `more`; `None`
    /// when a load is already running or there is nothing more, otherwise the
    /// cursor to ask with.
    pub fn begin(&mut self, more: bool) -> Option<Option<String>> {
        if self.state == LoadState::Loading || (more && self.next.is_none()) {
            return None;
        }
        self.state = LoadState::Loading;
        Some(if more { self.next.clone() } else { None })
    }

    /// Takes in the page asked for with `cursor`. A first page is merged into
    /// what is held: everything older than its last item stays, so a refresh
    /// after a new call does not throw away the pages scrolled through.
    pub fn accept(&mut self, cursor: Option<&str>, page: Page<T>) {
        self.state = LoadState::Idle;
        self.loaded = true;
        if cursor.is_some() {
            if self.next.as_deref() == cursor {
                self.items.extend(page.items);
                self.next = page.next;
            }
            return;
        }
        let kept = page
            .items
            .last()
            .and_then(|last| self.items.iter().position(|held| held.key() == last.key()))
            .map(|seam| self.items.split_off(seam + 1));
        self.items = page.items;
        match kept {
            Some(older) if !older.is_empty() => self.items.extend(older),
            _ => self.next = page.next,
        }
    }

    pub fn fail(&mut self, reason: String) {
        self.state = LoadState::Failed(reason);
    }

    /// Forgets everything, for another phone or a feature no longer shared.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn update(&mut self, key: &str, change: impl FnOnce(&mut T)) {
        if let Some(item) = self.items.iter_mut().find(|item| item.key() == key) {
            change(item);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Row(&'static str);

    impl Keyed for Row {
        fn key(&self) -> &str {
            self.0
        }
    }

    fn page(rows: &[&'static str], next: Option<&str>) -> Page<Row> {
        Page {
            items: rows.iter().copied().map(Row).collect(),
            next: next.map(str::to_owned),
        }
    }

    fn keys(paged: &Paged<Row>) -> Vec<&str> {
        paged.items().iter().map(|row| row.0).collect()
    }

    #[test]
    fn pages_append_in_order_and_stop_at_the_end() {
        let mut calls = Paged::default();
        assert_eq!(calls.begin(false), Some(None));
        assert_eq!(calls.begin(false), None, "one load at a time");
        calls.accept(None, page(&["d", "c"], Some("c")));
        assert_eq!(calls.begin(true), Some(Some("c".to_owned())));
        calls.accept(Some("c"), page(&["b", "a"], None));
        assert_eq!(keys(&calls), ["d", "c", "b", "a"]);
        assert_eq!(calls.begin(true), None);
    }

    #[test]
    fn a_refreshed_first_page_keeps_the_older_pages() {
        let mut calls = Paged::default();
        calls.accept(None, page(&["d", "c"], Some("c")));
        calls.accept(Some("c"), page(&["b", "a"], None));
        calls.accept(None, page(&["e", "d"], Some("d")));
        assert_eq!(keys(&calls), ["e", "d", "c", "b", "a"]);
        assert!(!calls.has_more());
    }

    #[test]
    fn a_first_page_with_nothing_in_common_starts_over() {
        let mut calls = Paged::default();
        calls.accept(None, page(&["b", "a"], None));
        calls.accept(None, page(&["z", "y"], Some("y")));
        assert_eq!(keys(&calls), ["z", "y"]);
        assert!(calls.has_more());
    }

    #[test]
    fn a_stale_page_is_dropped() {
        let mut calls = Paged::default();
        calls.accept(None, page(&["b"], Some("b")));
        calls.accept(Some("old"), page(&["x"], None));
        assert_eq!(keys(&calls), ["b"]);
    }
}
