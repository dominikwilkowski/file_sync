//! What the worker threads last reported, shaped for the screen.

use std::time::Duration;

use super::texts::Language;
use crate::engine::{Progress, Side};

/// How far the scan of one folder has come.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scanned {
	pub files: usize,
	pub folder: String,
}

/// How far verifying or copying has come.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Transfer {
	pub done: usize,
	pub total: usize,
	pub bytes_done: u64,
	pub bytes_total: u64,
	pub folder: String,
}

impl Transfer {
	/// Share of the work that is done, by bytes, or by files when every
	/// file is empty.
	fn fraction(&self) -> f32 {
		if self.bytes_total > 0 {
			self.bytes_done as f32 / self.bytes_total as f32
		} else if self.total > 0 {
			self.done as f32 / self.total as f32
		} else {
			0.0
		}
	}
}

/// The step a running comparison or sync is in, with its latest numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activity {
	Scanning {
		source: Scanned,
		target: Scanned,
		/// How many files both folders held together last time, if known.
		expected: Option<usize>,
	},
	Verifying(Transfer),
	Copying(Transfer),
}

impl Activity {
	/// A step has to run this long before its pace says anything.
	const SETTLING: Duration = Duration::from_secs(5);
	/// Below this share the pace is still too rough to extrapolate from.
	const FIRST_STEPS: f32 = 0.03;
	/// The most a scan claims while its total is only last time's count.
	const NEARLY_DONE: f32 = 0.99;

	/// A comparison that has not reported anything yet. `expected` is the
	/// number of files both folders held together at the last comparison.
	pub fn comparing(expected: Option<usize>) -> Self {
		Self::Scanning {
			source: Scanned::default(),
			target: Scanned::default(),
			expected,
		}
	}

	/// A sync that has not reported anything yet.
	pub fn copying() -> Self {
		Self::Copying(Transfer::default())
	}

	/// Takes in one progress event from the engine.
	pub fn record(&mut self, progress: Progress) {
		match (progress, &mut *self) {
			(
				Progress::Scanning {
					side,
					files,
					folder,
				},
				Self::Scanning { source, target, .. },
			) => {
				let scanned = match side {
					Side::Source => source,
					Side::Target => target,
				};
				*scanned = Scanned { files, folder };
			},
			// A scan event that arrives after scanning is over is stale.
			(Progress::Scanning { .. }, _) => {},
			(
				Progress::Verifying {
					done,
					total,
					bytes_done,
					bytes_total,
					folder,
				},
				_,
			) => {
				*self = Self::Verifying(Transfer {
					done,
					total,
					bytes_done,
					bytes_total,
					folder,
				});
			},
			(
				Progress::Copying {
					done,
					total,
					bytes_done,
					bytes_total,
					folder,
				},
				_,
			) => {
				*self = Self::Copying(Transfer {
					done,
					total,
					bytes_done,
					bytes_total,
					folder,
				});
			},
		}
	}

	/// What is happening, as a heading.
	pub fn headline(&self, language: &dyn Language) -> &'static str {
		match self {
			Self::Scanning { .. } => language.reading_folders(),
			Self::Verifying(_) => language.checking_files(),
			Self::Copying(_) => language.copying_files(),
		}
	}

	/// The numbers and the folder being worked on, one line each.
	pub fn details(&self, language: &dyn Language) -> Vec<String> {
		match self {
			Self::Scanning {
				source,
				target,
				expected,
			} => vec![
				match expected {
					Some(expected) if self.found() < *expected => {
						language.found_of(self.found(), *expected)
					},
					_ => language.found(self.found()),
				},
				language.reading(Side::Source, &source.folder),
				language.reading(Side::Target, &target.folder),
			],
			Self::Verifying(transfer) => vec![
				language.verified(transfer.done, transfer.total),
				language.current_folder(&transfer.folder),
			],
			Self::Copying(transfer) => vec![
				language.copied_so_far(
					transfer.done,
					transfer.total,
					transfer.bytes_done,
					transfer.bytes_total,
				),
				language.current_folder(&transfer.folder),
			],
		}
	}

	/// A guess at how long the current step still takes, given how long it
	/// has been running. `None` while there is too little to go on.
	pub fn remaining(&self, elapsed: Duration) -> Option<Duration> {
		let done = self.fraction()?;
		let settled = elapsed >= Self::SETTLING
			&& (Self::FIRST_STEPS..Self::NEARLY_DONE).contains(&done);
		settled.then(|| elapsed.mul_f32((1.0 - done) / done))
	}

	/// How full the progress bar is; `None` while the total is unknown.
	///
	/// A scan only knows where it stands when an earlier comparison counted
	/// the files. Should the folders have grown since, it stays just short
	/// of full instead of claiming to be done.
	pub fn fraction(&self) -> Option<f32> {
		match self {
			Self::Scanning { expected, .. } => {
				let expected = expected.filter(|expected| *expected > 0)?;
				let done = self.found() as f32 / expected as f32;
				Some(done.min(Self::NEARLY_DONE))
			},
			Self::Verifying(transfer) | Self::Copying(transfer) => {
				Some(transfer.fraction())
			},
		}
	}

	/// How many files a scan has come across on both sides together.
	fn found(&self) -> usize {
		match self {
			Self::Scanning { source, target, .. } => source.files + target.files,
			Self::Verifying(_) | Self::Copying(_) => 0,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ui::texts::German;

	impl Activity {
		fn after(mut self, events: impl IntoIterator<Item = Progress>) -> Self {
			events.into_iter().for_each(|event| self.record(event));
			self
		}
	}

	impl Progress {
		fn scanning(side: Side, files: usize, folder: &str) -> Self {
			Self::Scanning {
				side,
				files,
				folder: folder.into(),
			}
		}

		fn verifying(done: usize, bytes_done: u64) -> Self {
			Self::Verifying {
				done,
				total: 4,
				bytes_done,
				bytes_total: 200,
				folder: "2019".into(),
			}
		}

		fn copying(done: usize, bytes_done: u64, bytes_total: u64) -> Self {
			Self::Copying {
				done,
				total: 4,
				bytes_done,
				bytes_total,
				folder: "2019/Urlaub".into(),
			}
		}
	}

	#[test]
	fn scanning_keeps_the_latest_folder_of_each_side() {
		let activity = Activity::comparing(None).after([
			Progress::scanning(Side::Source, 10, "2018"),
			Progress::scanning(Side::Target, 7, "alt"),
			Progress::scanning(Side::Source, 25, "2019/Urlaub"),
		]);

		assert_eq!(activity.headline(&German), German.reading_folders());
		assert_eq!(
			activity.details(&German),
			["32 Dateien gefunden", "Quelle: 2019/Urlaub", "Ziel: alt"]
		);
	}

	#[test]
	fn scanning_has_no_known_end() {
		assert_eq!(Activity::comparing(None).fraction(), None);
	}

	#[test]
	fn scanning_counts_towards_the_number_seen_last_time() {
		let activity = Activity::comparing(Some(200)).after([
			Progress::scanning(Side::Source, 30, "2018"),
			Progress::scanning(Side::Target, 20, "alt"),
		]);

		assert_eq!(activity.fraction(), Some(0.25));
		assert_eq!(activity.details(&German)[0], "50 von etwa 200 Dateien gelesen");
	}

	#[test]
	fn a_folder_that_grew_past_the_last_count_never_shows_as_finished() {
		let activity = Activity::comparing(Some(40)).after([Progress::scanning(
			Side::Source,
			50,
			"2018",
		)]);

		assert!(activity.fraction().unwrap() < 1.0);
		assert_eq!(activity.details(&German)[0], "50 Dateien gefunden");
	}

	#[test]
	fn time_remaining_follows_from_the_pace_so_far() {
		let quarter_done =
			Activity::copying().after([Progress::copying(1, 50, 200)]);

		assert_eq!(
			quarter_done.remaining(Duration::from_secs(60)),
			Some(Duration::from_secs(180))
		);
	}

	#[test]
	fn there_is_no_guess_before_there_is_something_to_go_on() {
		let scanning = Activity::comparing(None);
		let just_started =
			Activity::copying().after([Progress::copying(0, 1, 200)]);
		let quarter_done =
			Activity::copying().after([Progress::copying(1, 50, 200)]);

		assert_eq!(scanning.remaining(Duration::from_secs(60)), None);
		assert_eq!(just_started.remaining(Duration::from_secs(60)), None);
		assert_eq!(quarter_done.remaining(Duration::from_secs(2)), None);
	}

	#[test]
	fn verifying_takes_over_from_scanning() {
		let activity = Activity::comparing(None).after([
			Progress::scanning(Side::Source, 10, "2018"),
			Progress::verifying(1, 50),
		]);

		assert_eq!(activity.headline(&German), German.checking_files());
		assert_eq!(
			activity.details(&German),
			["1 von 4 Dateien geprüft", "Ordner: 2019"]
		);
		assert_eq!(activity.fraction(), Some(0.25));
	}

	#[test]
	fn a_late_scan_event_does_not_undo_verifying() {
		let activity = Activity::comparing(None).after([
			Progress::verifying(1, 50),
			Progress::scanning(Side::Target, 99, "spät"),
		]);

		assert_eq!(activity.headline(&German), German.checking_files());
	}

	#[test]
	fn copying_shows_files_bytes_and_the_folder() {
		let activity = Activity::copying().after([Progress::copying(3, 150, 200)]);

		assert_eq!(activity.headline(&German), German.copying_files());
		assert_eq!(
			activity.details(&German),
			[
				"3 von 4 Dateien kopiert (150 Bytes von 200 Bytes)",
				"Ordner: 2019/Urlaub"
			]
		);
		assert_eq!(activity.fraction(), Some(0.75));
	}

	#[test]
	fn a_copy_that_has_not_started_is_at_zero() {
		assert_eq!(Activity::copying().headline(&German), German.copying_files());
		assert_eq!(Activity::copying().fraction(), Some(0.0));
	}

	#[test]
	fn empty_files_are_counted_by_number() {
		let activity = Activity::copying().after([Progress::copying(2, 0, 0)]);

		assert_eq!(activity.fraction(), Some(0.5));
	}
}
