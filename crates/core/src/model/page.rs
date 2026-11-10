/// One page of a collection, newest first, and the cursor of the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}

/// How many rows to ask the phone for at a time; it may answer with fewer.
pub const PAGE_LIMIT: u16 = 100;
