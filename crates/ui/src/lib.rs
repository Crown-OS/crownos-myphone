//! The CrownUI window of CrownOS Phone. [`shell`] draws everything over a
//! [`Store`](state::Store) and starts no worker, so tests drive it with a
//! store filled by hand; the app crate wires the workers to it.

pub mod app;
pub mod state;
pub mod util;
pub mod views;

#[cfg(test)]
mod tests;

pub use views::shell::shell;
