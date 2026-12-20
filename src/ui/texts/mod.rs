//! Every word the user reads. Nothing outside this module contains
//! user-facing text, and nothing in here decides behaviour.
//!
//! Each language is one type that implements [`Language`]; the compiler
//! then makes sure no language is missing a phrase. [`Locale`] picks the
//! one that fits the system. What there is to say about a duration or a
//! failure is settled once, in [`Remaining`] and [`Reason`]; a language
//! only words it.

/// Plain phrases, one line each instead of one method each.
///
/// Inside [`Language`] it takes the names and declares them; inside a
/// language it takes each name with its wording. Either way every phrase
/// becomes a method that hands back its text, so a language that lacks a
/// phrase, or has one too many, does not compile.
macro_rules! phrases {
	($($(#[$note:meta])* $name:ident),* $(,)?) => {
		$($(#[$note])* fn $name(&self) -> &'static str;)*
	};
	($($name:ident: $text:literal),* $(,)?) => {
		$(fn $name(&self) -> &'static str {
			$text
		})*
	};
}

mod english;
mod german;
mod locale;
mod numbers;
mod reason;
mod remaining;

use std::path::Path;

pub use english::English;
pub use german::German;
pub use locale::Locale;
pub use numbers::Numbers;
pub use reason::Reason;
pub use remaining::Remaining;

use super::status::Status;
use crate::{
	engine::{Error, Side},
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

	phrases! {
		// Folders
		no_folder,
		choose_folder,
		change_folder,
		not_connected,
		/// What the chosen folder itself is called among its subfolders.
		top_folder,

		// Buttons
		compare,
		compare_again,
		compare_thoroughly,
		cancel,
		copy,
		quit,

		// Hints below the compare buttons
		hint_choose_both,
		hint_connect,
		hint_modes,

		// Running work
		reading_folders,
		checking_files,
		copying_files,

		// The result of a comparison
		all_identical,
		all_identical_detail,
		nothing_missing,
		nothing_missing_detail,
		/// On the copy button once every line has been left out.
		nothing_selected,

		// Copying and errors
		nothing_deleted,
		failed,

		// Updates and the About window
		check_for_updates,
		checking_for_updates,
		up_to_date,
		/// The button that installs an update.
		update_now,
		/// The button that opens the download page instead, for a copy of
		/// the app that cannot replace itself.
		download_update,
		update_later,
		/// Why an update cannot start while work is running.
		update_waits,
		update_failed,
		try_again,
	}

	// Folders
	/// The name of a side: source or target.
	fn side(&self, side: Side) -> &'static str;
	/// What happens to a side: it is read, or it is written to.
	fn role(&self, side: Side) -> &'static str;

	// Running work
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
	fn remaining(&self, remaining: Remaining) -> String;

	// The result of a comparison
	/// One file, or so many files.
	fn files(&self, number: usize) -> String;
	/// The name of the group of files with a status.
	fn group(&self, status: Status) -> &'static str;
	/// What a sync does with files of a group.
	fn effect(&self, status: Status) -> &'static str;
	/// A folder that one side lacks entirely, and how much it holds.
	fn whole_folder(&self, files: usize) -> String;
	/// The note about files and folders a comparison could not read.
	fn unreadable(&self, number: usize) -> String;
	/// The last line of a list that was cut short.
	fn more(&self, number: usize) -> String;

	// Copying
	/// The label of the button that starts copying.
	fn copy_button(&self, files: usize, bytes: u64) -> String;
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
	/// The heading above the files a sync could not copy.
	fn not_copied(&self, files: usize) -> String;

	// Errors
	/// Turns an engine error into a sentence for the user. Paths inside one
	/// of the two folders are named relative to it.
	fn describe(&self, error: &Error, folders: Folders) -> String;
	/// Why the operating system refused, in words a non-technical reader
	/// knows.
	fn reason(&self, reason: Reason) -> String;

	// Updates and the About window
	/// The name of the About window: "About file_sync".
	fn about(&self, app: &str) -> String;
	/// "Version 1.2.3".
	fn version(&self, version: Version) -> String;
	fn update_available(&self, version: Version) -> String;
	fn installing_update(&self, version: Version) -> String;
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
	fn status(&self, status: Status) -> String {
		format!("{}: {}", self.group(status), self.effect(status))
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
