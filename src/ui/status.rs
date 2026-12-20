//! How files stand after a comparison.

use crate::engine::{Change, Diff};

/// The same on both sides, or different in one of the engine's three ways.
/// The engine lists only what differs; the screen also counts what does
/// not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
	Identical,
	Changed(Change),
}

impl Status {
	/// Every status, in the order the summary lists them.
	pub const ALL: [Self; 4] = [
		Self::Identical,
		Self::Changed(Change::MissingInTarget),
		Self::Changed(Change::Different),
		Self::Changed(Change::OnlyInTarget),
	];

	/// How many files a comparison found with this status.
	pub fn count(self, diff: &Diff) -> usize {
		match self {
			Self::Identical => diff.identical,
			Self::Changed(change) => diff.count(change),
		}
	}
}
