//! Finds, downloads and installs newer versions of the app from its GitHub
//! releases. No UI, no user-facing text.

mod error;
mod github;
mod installation;
mod release;
mod updater;
mod version;

#[cfg(test)]
pub(crate) mod tests;

pub use error::Error;
pub use github::{GitHub, Server};
pub use installation::Installation;
pub use release::Release;
pub use updater::{Updater, Updates};
pub use version::Version;
