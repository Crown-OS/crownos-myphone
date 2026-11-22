use std::collections::HashMap;

use crownui::{
    ext::ImageId,
    prelude::{Cx, Signal, Size, Store as Cell},
};

/// A contact photo by its blob key.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Photo {
    Fetching,
    Ready { image: ImageId, size: Size },
    Missing,
}

#[derive(Clone, Copy)]
pub struct Photos {
    pub images: Cell<HashMap<String, Photo>>,
    pub revision: Signal<u64>,
}

impl Photos {
    pub fn new(cx: &mut Cx) -> Self {
        Self {
            images: cx.store(HashMap::new()),
            revision: cx.signal(0),
        }
    }
}
