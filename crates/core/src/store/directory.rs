use crate::{
    model::{contact::Contact, page::Page},
    store::paged::LoadState,
    util::phone_number::same_line,
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Sync {
    revision: u64,
    contacts: Vec<Contact>,
}

/// The phone's whole address book, synced page by page whenever its revision
/// moves and swapped in at once when the last page arrived.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Directory {
    contacts: Vec<Contact>,
    revision: Option<u64>,
    sync: Option<Sync>,
    state: LoadState,
}

impl Directory {
    #[must_use]
    pub fn contacts(&self) -> &[Contact] {
        &self.contacts
    }

    #[must_use]
    pub const fn state(&self) -> &LoadState {
        &self.state
    }

    #[must_use]
    pub const fn is_loaded(&self) -> bool {
        self.revision.is_some()
    }

    /// How many contacts the sync under way has received so far.
    #[must_use]
    pub fn synced(&self) -> Option<usize> {
        self.sync.as_ref().map(|sync| sync.contacts.len())
    }

    /// Starts a sync unless one is running or `revision` is already held and
    /// not `forced`; `true` when the first page should be asked for.
    pub fn begin(&mut self, revision: u64, forced: bool) -> bool {
        if self.sync.is_some() || (!forced && self.revision == Some(revision)) {
            return false;
        }
        self.sync = Some(Sync {
            revision,
            contacts: Vec::new(),
        });
        self.state = LoadState::Loading;
        true
    }

    /// Takes in the next page; the cursor to ask for after it, or `None` once
    /// the sync is complete.
    pub fn accept(&mut self, page: Page<Contact>) -> Option<String> {
        let sync = self.sync.as_mut()?;
        sync.contacts.extend(page.items);
        if page.next.is_some() {
            return page.next;
        }
        let Sync {
            revision,
            mut contacts,
        } = self.sync.take()?;
        contacts.sort_by_cached_key(|contact| contact.display_name().to_lowercase());
        contacts.dedup_by(|later, earlier| later.key == earlier.key);
        self.contacts = contacts;
        self.revision = Some(revision);
        self.state = LoadState::Idle;
        None
    }

    pub fn fail(&mut self, reason: String) {
        self.sync = None;
        self.state = LoadState::Failed(reason);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The contact one of whose numbers reaches the same line as `number`.
    #[must_use]
    pub fn find_by_number(&self, number: &str) -> Option<&Contact> {
        self.contacts.iter().find(|contact| {
            contact
                .numbers
                .iter()
                .any(|candidate| same_line(&candidate.number, number))
        })
    }

    #[must_use]
    pub fn find(&self, key: &str) -> Option<&Contact> {
        self.contacts.iter().find(|contact| contact.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::contact::{ContactNumber, NumberLabel};

    fn contact(key: &str, name: &str, number: &str) -> Contact {
        Contact {
            key: key.to_owned(),
            name: name.to_owned(),
            starred: false,
            numbers: vec![ContactNumber {
                number: number.to_owned(),
                label: NumberLabel::Mobile,
            }],
            emails: Vec::new(),
            organization: None,
            photo_key: None,
        }
    }

    fn names(directory: &Directory) -> Vec<&str> {
        directory
            .contacts()
            .iter()
            .map(|contact| contact.name.as_str())
            .collect()
    }

    #[test]
    fn a_sync_swaps_in_sorted_contacts_once_complete() {
        let mut directory = Directory::default();
        assert!(directory.begin(3, false));
        assert!(!directory.begin(3, false), "one sync at a time");
        let next = directory.accept(Page {
            items: vec![contact("2", "bob", "555 0102")],
            next: Some("b".to_owned()),
        });
        assert_eq!(next.as_deref(), Some("b"));
        assert!(names(&directory).is_empty(), "nothing shown mid-sync");
        assert_eq!(directory.synced(), Some(1));
        let next = directory.accept(Page {
            items: vec![contact("1", "Ada", "555 0101")],
            next: None,
        });
        assert_eq!(next, None);
        assert_eq!(names(&directory), ["Ada", "bob"]);
        assert!(!directory.begin(3, false), "revision 3 is held");
        assert!(directory.begin(3, true));
    }

    #[test]
    fn numbers_find_their_contact_whatever_the_format() {
        let mut directory = Directory::default();
        directory.begin(1, false);
        directory.accept(Page {
            items: vec![contact("1", "Ada", "+44 7700 900123")],
            next: None,
        });
        assert_eq!(
            directory
                .find_by_number("07700900123")
                .map(|found| found.name.as_str()),
            Some("Ada")
        );
        assert!(directory.find_by_number("07700900999").is_none());
    }
}
