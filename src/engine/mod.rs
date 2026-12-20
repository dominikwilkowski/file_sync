//! Scanning, comparing and copying. No UI, no user-facing text.

mod compare;
mod error;
mod ignore;
mod progress;
mod scan;
mod sync;

#[cfg(test)]
pub(crate) mod tests;

pub use compare::{Change, Diff, DiffEntry, Extent, Finding, Mode};
pub use error::Error;
pub use ignore::SystemFiles;
pub use progress::{Progress, Report, Side};
pub use scan::{FileInfo, Listing};
pub use sync::SyncReport;

/// How much of a file is read or written at a time. Progress and
/// cancellation are checked once per chunk.
const CHUNK_SIZE: usize = 1024 * 1024;
