//! What CrownOS Phone knows about a paired phone, as plain data: calls,
//! voicemail, contacts and the continuity state around them, the paged stores
//! that hold them, and the messages its workers exchange with the window.

pub mod bridge;
pub mod error;
pub mod model;
pub mod store;
pub mod uri;
pub mod util;
