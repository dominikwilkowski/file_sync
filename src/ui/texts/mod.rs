//! Every word the user reads. Nothing outside this module contains
//! user-facing text, and nothing in here decides behaviour.
//!
//! Each language is one type that implements [`Language`]; the compiler
//! then makes sure no language is missing a phrase. [`Locale`] picks the
//! one that fits the system.

mod english;
mod german;
mod locale;
mod numbers;

use std::{io, path::Path, time::Duration};

pub use english::English;
pub use german::German;
pub use locale::Locale;
pub use numbers::Numbers;

use crate::{
	engine::{Change, Error, Side},
	update::{Error as UpdateError, Version},
};

/// The two folders the user chose. Paths below them are shown relative to
/// them, the way the user thinks of them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Folders<'a> {
	pub source: Option<&'a Path>,
	pub target: Option<&'a Path>,
}

/// The wording of the app in one language.
pub trait Language {
	/// The language's ISO 639 code, as system language lists spell it.
	fn code(&self) -> &'static str;
	/// How this language writes numbers.
	fn numbers(&self) -> Numbers;
	/// `text` in this language's quotation marks.
	fn quote(&self, text: &str) -> String;

	// Folders
	fn no_folder(&self) -> &'static str;
	fn choose_folder(&self) -> &'static str;
	fn change_folder(&self) -> &'static str;
	fn not_connected(&self) -> &'static str;
	/// The name of a side: source or target.
	fn side(&self, side: Side) -> &'static str;
	/// What happens to a side: it is read, or it is written to.
	fn role(&self, side: Side) -> &'static str;
	/// What the chosen folder itself is called among its subfolders.
	fn top_folder(&self) -> &'static str;

	// Buttons
	fn compare(&self) -> &'static str;
	fn compare_again(&self) -> &'static str;
	fn compare_thoroughly(&self) -> &'static str;
	fn cancel(&self) -> &'static str;
	fn copy(&self) -> &'static str;
	fn quit(&self) -> &'static str;
	/// The label of the button that starts copying.
	fn copy_button(&self, files: usize, bytes: u64) -> String;

	// Hints below the compare buttons
	fn hint_choose_both(&self) -> &'static str;
	fn hint_connect(&self) -> &'static str;
	fn hint_modes(&self) -> &'static str;

	// Running work
	fn reading_folders(&self) -> &'static str;
	fn checking_files(&self) -> &'static str;
	fn copying_files(&self) -> &'static str;
	/// How many files a scan has come across.
	fn found(&self, files: usize) -> String;
	/// The same, counted towards the number the last comparison found.
	fn found_of(&self, found: usize, expected: usize) -> String;
	/// The folder being worked on.
	fn current_folder(&self, folder: &str) -> String;
	fn verified(&self, done: usize, total: usize) -> String;
	fn copied_so_far(
		&self,
		done: usize,
		total: usize,
		bytes_done: u64,
		bytes_total: u64,
	) -> String;
	/// A rough "about four minutes left".
	fn remaining(&self, time: Duration) -> String;

	// The result of a comparison
	fn identical(&self) -> &'static str;
	/// What the sign for identical files stands for.
	fn identical_status(&self) -> &'static str;
	fn all_identical(&self) -> &'static str;
	fn all_identical_detail(&self) -> &'static str;
	fn nothing_missing(&self) -> &'static str;
	fn nothing_missing_detail(&self) -> &'static str;
	/// One file, or so many files.
	fn files(&self, number: usize) -> String;
	/// The name of a group of differences.
	fn change(&self, change: Change) -> &'static str;
	/// What a sync does with files of a group.
	fn effect(&self, change: Change) -> &'static str;
	/// A folder that one side lacks entirely, and how much it holds.
	fn whole_folder(&self, files: usize) -> String;
	/// The note about files and folders a comparison could not read.
	fn unreadable(&self, number: usize) -> String;
	/// The last line of a list that was cut short.
	fn more(&self, number: usize) -> String;

	// Copying
	/// The question asked before anything is written.
	fn confirm_title(&self, files: usize) -> String;
	/// The small print of that question: from where, to where, and what
	/// happens to files that are already there.
	fn confirm_detail(
		&self,
		source: &Path,
		target: &Path,
		replaced: usize,
	) -> String;
	fn copied(&self, files: usize, bytes: u64) -> String;
	fn nothing_deleted(&self) -> &'static str;
	/// The heading above the files a sync could not copy.
	fn not_copied(&self, files: usize) -> String;

	// Errors
	fn failed(&self) -> &'static str;
	/// Turns an engine error into a sentence for the user. Paths inside one
	/// of the two folders are named relative to it.
	fn describe(&self, error: &Error, folders: Folders) -> String;
	/// Why the operating system refused, in words a non-technical reader
	/// knows.
	fn reason(&self, error: &io::Error) -> String;

	// Updates and the About window
	/// The name of the About window: "About file_sync".
	fn about(&self, app: &str) -> String;
	/// "Version 1.2.3".
	fn version(&self, version: Version) -> String;
	fn check_for_updates(&self) -> &'static str;
	fn checking_for_updates(&self) -> &'static str;
	fn up_to_date(&self) -> &'static str;
	fn update_available(&self, version: Version) -> String;
	/// The button that installs an update.
	fn update_now(&self) -> &'static str;
	/// The button that opens the download page instead, for a copy of the
	/// app that cannot replace itself.
	fn download_update(&self) -> &'static str;
	fn update_later(&self) -> &'static str;
	fn installing_update(&self, version: Version) -> String;
	/// Why an update cannot start while work is running.
	fn update_waits(&self) -> &'static str;
	fn update_failed(&self) -> &'static str;
	fn try_again(&self) -> &'static str;
	/// Turns an updater error into a sentence for the user.
	fn describe_update(&self, error: &UpdateError) -> String;

	/// A whole number with this language's thousands separators.
	fn count(&self, number: usize) -> String {
		self.numbers().count(number)
	}

	/// A file size the way Finder shows it.
	fn size(&self, bytes: u64) -> String {
		self.numbers().size(bytes)
	}

	/// A folder relative to the chosen one; the chosen one itself has a name.
	fn folder<'a>(&self, folder: &'a str) -> &'a str {
		if folder.is_empty() {
			self.top_folder()
		} else {
			folder
		}
	}

	/// Which folder a scan is reading on one side.
	fn reading(&self, side: Side, folder: &str) -> String {
		format!("{}: {}", self.side(side), self.folder(folder))
	}

	/// What a status sign stands for, shown when the pointer rests on it.
	fn status(&self, change: Change) -> String {
		format!("{}: {}", self.change(change), self.effect(change))
	}

	/// A path the way the user thinks of it: relative to the folder it lies
	/// in, with that folder's name, or in full when it lies in neither.
	fn place(&self, path: &Path, folders: Folders) -> String {
		let inside = |side: Side, folder: Option<&Path>| {
			let relative = path.strip_prefix(folder?).ok()?;
			(!relative.as_os_str().is_empty()).then(|| {
				let relative = relative.display().to_string();
				format!("{} ({})", self.quote(&relative), self.side(side))
			})
		};
		inside(Side::Source, folders.source)
			.or_else(|| inside(Side::Target, folders.target))
			.unwrap_or_else(|| self.quote(&path.display().to_string()))
	}
}
