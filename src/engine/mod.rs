//! Scanning, comparing and copying. No UI, no user-facing text.

mod alias;
mod compare;
mod error;
mod ignore;
mod progress;
mod scan;
mod sync;

#[cfg(test)]
pub(crate) mod tests;

// Only the screenshot tool builds a comparison by hand.
#[cfg(feature = "preview")]
pub use compare::DiffEntry;
pub use compare::{Change, Diff, Finding, Mode};
pub use error::Error;
pub use ignore::SystemFiles;
pub use progress::{Progress, Side, Transfer, Watch};
pub use scan::Listing;
pub use sync::SyncReport;

/// How much of a file is read or written at a time. Progress and
/// cancellation are checked once per chunk.
const CHUNK_SIZE: usize = 1024 * 1024;
