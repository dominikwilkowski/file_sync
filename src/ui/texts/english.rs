use std::path::Path;

use super::{Folders, Language, Numbers, Reason, Remaining};
use crate::ui::status::Status;
use crate::{
	engine::{Change, Error, Side},
	update::{Error as UpdateError, Version},
};

/// The English wording of the app.
pub struct English;

impl Language for English {
	fn code(&self) -> &'static str {
		"en"
	}

	fn numbers(&self) -> Numbers {
		Numbers {
			thousands: ',',
			decimal: '.',
			byte: "byte",
			bytes: "bytes",
		}
	}

	fn quote(&self, text: &str) -> String {
		format!("“{text}”")
	}

	phrases! {
		// Folders
		no_folder: "No folder chosen",
		choose_folder: "Choose folder",
		change_folder: "Change",
		not_connected: "Drive not connected",
		top_folder: "top folder",

		// Buttons
		compare: "Compare",
		compare_again: "Compare again",
		compare_thoroughly: "Check thoroughly",
		cancel: "Cancel",
		copy: "Copy",
		quit: "Quit",

		// Hints below the compare buttons
		hint_choose_both: "Please choose both folders first.",
		hint_connect: "Please connect the drive first. After that, things carry on \
			here by themselves.",
		hint_modes: "“Compare” checks the name, size and date of every file. \
			“Check thoroughly” also reads every file completely and takes several \
			hours on large folders.",

		// Running work
		reading_folders: "Reading folders",
		checking_files: "Checking files thoroughly",
		copying_files: "Copying files",

		// The result of a comparison
		all_identical: "Everything matches",
		all_identical_detail: "Both folders contain the same files.",
		nothing_missing: "Nothing is missing in the target",
		nothing_missing_detail: "Every file of the source is in the target. The \
			target holds additional files, which stay as they are.",
		nothing_selected: "Nothing selected to copy",

		// Copying and errors
		nothing_deleted: "Nothing was deleted in the target.",
		failed: "That did not work",

		// Updates and the About window
		check_for_updates: "Check for updates",
		checking_for_updates: "Checking for updates…",
		up_to_date: "This is the latest version.",
		update_now: "Update",
		download_update: "Download",
		update_later: "Later",
		update_waits: "Possible once the running work has finished.",
		update_failed: "The update did not work",
		try_again: "Try again",
	}

	fn side(&self, side: Side) -> &'static str {
		match side {
			Side::Source => "Source",
			Side::Target => "Target",
		}
	}

	fn role(&self, side: Side) -> &'static str {
		match side {
			Side::Source => "read only",
			Side::Target => "write only",
		}
	}

	fn copy_button(&self, files: usize, bytes: u64) -> String {
		format!("Copy {} ({})", self.files(files), self.size(bytes))
	}

	fn found(&self, files: usize) -> String {
		format!("{} found", self.files(files))
	}

	fn found_of(&self, found: usize, expected: usize) -> String {
		format!("{} of about {} read", self.count(found), self.files(expected))
	}

	fn current_folder(&self, folder: &str) -> String {
		format!("Folder: {}", self.folder(folder))
	}

	fn verified(&self, done: usize, total: usize) -> String {
		format!("{} of {} checked", self.count(done), self.files(total))
	}

	fn copied_so_far(
		&self,
		done: usize,
		total: usize,
		bytes_done: u64,
		bytes_total: u64,
	) -> String {
		format!(
			"{} of {} copied ({} of {})",
			self.count(done),
			self.files(total),
			self.size(bytes_done),
			self.size(bytes_total)
		)
	}

	fn remaining(&self, remaining: Remaining) -> String {
		match remaining {
			Remaining::LessThanAMinute => "less than a minute left".into(),
			Remaining::Minutes(1) => "about 1 minute left".into(),
			Remaining::Minutes(minutes) => format!("about {minutes} minutes left"),
			Remaining::Hours(hours) => format!("about {hours} hours left"),
		}
	}

	fn files(&self, number: usize) -> String {
		match number {
			1 => "1 file".into(),
			_ => format!("{} files", self.count(number)),
		}
	}

	fn group(&self, status: Status) -> &'static str {
		match status {
			Status::Identical => "Identical",
			Status::Changed(Change::MissingInTarget) => "Missing in target",
			Status::Changed(Change::Different) => "Different",
			Status::Changed(Change::OnlyInTarget) => "Only in target",
		}
	}

	fn effect(&self, status: Status) -> &'static str {
		match status {
			Status::Identical => "nothing to do",
			Status::Changed(Change::MissingInTarget) => {
				"will be copied to the target"
			},
			Status::Changed(Change::Different) => "will be replaced in the target",
			Status::Changed(Change::OnlyInTarget) => "stays as it is",
		}
	}

	fn whole_folder(&self, files: usize) -> String {
		format!("whole folder, {}", self.files(files))
	}

	fn unreadable(&self, number: usize) -> String {
		match number {
			1 => "1 folder or file could not be read and is missing from the \
			      result."
				.into(),
			_ => format!(
				"{} folders or files could not be read and are missing from the \
				 result.",
				self.count(number)
			),
		}
	}

	fn more(&self, number: usize) -> String {
		format!("and {} more", self.count(number))
	}

	fn confirm_title(&self, files: usize) -> String {
		format!("Copy {} to the target?", self.files(files))
	}

	fn confirm_detail(
		&self,
		source: &Path,
		target: &Path,
		replaced: usize,
	) -> String {
		let mut detail =
			format!("From: {}\nTo: {}\n\n", source.display(), target.display());
		if replaced > 0 {
			detail += &format!(
				"{} in the target will be replaced because they differ from the \
				 source.\n",
				self.files(replaced)
			);
		}
		detail + "Nothing is deleted in the target."
	}

	fn copied(&self, files: usize, bytes: u64) -> String {
		format!("{} copied ({})", self.files(files), self.size(bytes))
	}

	fn not_copied(&self, files: usize) -> String {
		format!("{} could not be copied:", self.files(files))
	}

	fn describe(&self, error: &Error, folders: Folders) -> String {
		match error {
			Error::FolderUnavailable { path } => format!(
				"The folder {} cannot be reached. Is the drive connected?",
				self.quote(&path.display().to_string())
			),
			Error::SameFolder => "Source and target are the same folder. Please \
			                      choose two different folders."
				.into(),
			Error::NestedFolders => "One folder lies inside the other. Please \
			                         choose two separate folders."
				.into(),
			Error::Read { path, source } => format!(
				"{} could not be read. {}",
				self.place(path, folders),
				self.reason(Reason::of(source))
			),
			Error::Write { path, source } => format!(
				"{} could not be written. {}",
				self.place(path, folders),
				self.reason(Reason::of(source))
			),
			Error::Cancelled => "The operation was cancelled.".into(),
		}
	}

	fn reason(&self, reason: Reason) -> String {
		match reason {
			Reason::NoPermission => "No permission.".into(),
			Reason::Missing => "The file is no longer there.".into(),
			Reason::NoSpace => "No storage space left.".into(),
			Reason::ReadOnly => "The drive is read-only.".into(),
			Reason::NameNotAllowed => {
				"The file name is not allowed on this drive.".into()
			},
			Reason::Disconnected => {
				"The connection to the drive was interrupted.".into()
			},
			Reason::Unexpected(error) => format!("Unexpected error: {error}."),
		}
	}

	fn about(&self, app: &str) -> String {
		format!("About {app}")
	}

	fn version(&self, version: Version) -> String {
		format!("Version {version}")
	}

	fn update_available(&self, version: Version) -> String {
		format!("Version {version} is available")
	}

	fn installing_update(&self, version: Version) -> String {
		format!("Installing version {version}…")
	}

	fn describe_update(&self, error: &UpdateError) -> String {
		match error {
			UpdateError::Unreachable => {
				"The update site cannot be reached. Is there an internet \
				 connection?"
					.into()
			},
			UpdateError::BadResponse => {
				"The update site gave an unexpected answer. Please try again later."
					.into()
			},
			UpdateError::NotInstallable => {
				"This copy of the app cannot update itself. Please download the \
				 new version."
					.into()
			},
			UpdateError::Untrusted => {
				"The update is not from the publisher of this app and was not \
				 installed."
					.into()
			},
			UpdateError::Write { source } => {
				format!(
					"The app could not be replaced. {}",
					self.reason(Reason::of(source))
				)
			},
			UpdateError::Tool { tool } => {
				format!("A step of the installation failed ({tool}).")
			},
		}
	}
}

#[cfg(test)]
mod tests {
	use std::{io, path::PathBuf, sync::Arc};

	use super::*;

	impl English {
		/// Describes an error when no folders are chosen.
		fn describe_plain(&self, error: &Error) -> String {
			self.describe(error, Folders::default())
		}
	}

	impl Folders<'static> {
		fn english() -> Self {
			Self {
				source: Some(Path::new("/Volumes/Photos")),
				target: Some(Path::new("/Volumes/Family/Backup")),
			}
		}
	}

	#[test]
	fn counts_get_a_comma_every_three_digits() {
		assert_eq!(English.count(999), "999");
		assert_eq!(English.count(12_431), "12,431");
		assert_eq!(English.count(1_234_567), "1,234,567");
	}

	#[test]
	fn sizes_use_decimal_units_and_a_point() {
		assert_eq!(English.size(0), "0 bytes");
		assert_eq!(English.size(1), "1 byte");
		assert_eq!(English.size(999), "999 bytes");
		assert_eq!(English.size(512_400), "512 KB");
		assert_eq!(English.size(4_200_000), "4.2 MB");
		assert_eq!(English.size(410_000_000), "410 MB");
		assert_eq!(English.size(1_300_000_000), "1.3 GB");
	}

	#[test]
	fn one_file_is_singular() {
		assert_eq!(English.files(1), "1 file");
		assert_eq!(English.files(0), "0 files");
		assert_eq!(English.files(12_431), "12,431 files");
	}

	#[test]
	fn the_chosen_folder_itself_has_a_name() {
		assert_eq!(English.folder(""), "top folder");
		assert_eq!(English.folder("2019/Holiday"), "2019/Holiday");
		assert_eq!(English.reading(Side::Target, ""), "Target: top folder");
	}

	#[test]
	fn progress_is_told_in_whole_sentences() {
		assert_eq!(English.found(12_431), "12,431 files found");
		assert_eq!(
			English.found_of(412_000, 537_464),
			"412,000 of about 537,464 files read"
		);
		assert_eq!(
			English.verified(1_204, 12_470),
			"1,204 of 12,470 files checked"
		);
		assert_eq!(
			English.copied_so_far(12, 39, 410_000_000, 1_300_000_000),
			"12 of 39 files copied (410 MB of 1.3 GB)"
		);
	}

	#[test]
	fn time_remaining_has_a_singular_and_a_plural() {
		assert_eq!(
			English.remaining(Remaining::LessThanAMinute),
			"less than a minute left"
		);
		assert_eq!(English.remaining(Remaining::Minutes(1)), "about 1 minute left");
		assert_eq!(
			English.remaining(Remaining::Minutes(4)),
			"about 4 minutes left"
		);
		assert_eq!(English.remaining(Remaining::Hours(2)), "about 2 hours left");
	}

	#[test]
	fn a_status_is_explained_by_its_name_and_what_a_sync_does() {
		assert_eq!(
			English.status(Status::Changed(Change::MissingInTarget)),
			"Missing in target: will be copied to the target"
		);
	}

	#[test]
	fn a_whole_folder_says_how_many_files_it_holds() {
		assert_eq!(English.whole_folder(1_234), "whole folder, 1,234 files");
		assert_eq!(English.whole_folder(1), "whole folder, 1 file");
	}

	#[test]
	fn the_copy_button_says_how_much_is_copied() {
		assert_eq!(
			English.copy_button(39, 1_300_000_000),
			"Copy 39 files (1.3 GB)"
		);
		assert_eq!(English.copy_button(1, 4_200_000), "Copy 1 file (4.2 MB)");
	}

	#[test]
	fn the_confirmation_names_both_folders_and_promises_no_deletion() {
		let text = English.confirm_detail(Path::new("/a"), Path::new("/b"), 0);

		assert!(text.contains("From: /a"), "{text}");
		assert!(text.contains("To: /b"), "{text}");
		assert!(text.contains("Nothing is deleted"), "{text}");
		assert!(!text.contains("replaced"), "{text}");
		assert_eq!(English.confirm_title(39), "Copy 39 files to the target?");
	}

	#[test]
	fn the_confirmation_warns_about_files_that_get_replaced() {
		let text = English.confirm_detail(Path::new("/a"), Path::new("/b"), 2);

		assert!(text.contains("2 files in the target will be replaced"), "{text}");
	}

	#[test]
	fn results_are_summed_up_in_a_sentence() {
		assert_eq!(English.copied(39, 1_300_000_000), "39 files copied (1.3 GB)");
		assert_eq!(English.not_copied(3), "3 files could not be copied:");
		assert_eq!(English.more(1_200), "and 1,200 more");
	}

	#[test]
	fn unreadable_items_have_a_singular_and_a_plural() {
		assert!(English.unreadable(1).starts_with("1 folder or file could not"));
		assert!(English.unreadable(4).starts_with("4 folders or files could not"));
	}

	#[test]
	fn a_path_in_a_chosen_folder_is_named_relative_to_it() {
		let unreadable = Error::Read {
			path: PathBuf::from("/Volumes/Photos/2016/Private"),
			source: io::ErrorKind::PermissionDenied.into(),
		};
		let unwritable = Error::Write {
			path: PathBuf::from("/Volumes/Family/Backup/2019/a.jpg"),
			source: io::ErrorKind::StorageFull.into(),
		};

		assert_eq!(
			English.describe(&unreadable, Folders::english()),
			"“2016/Private” (Source) could not be read. No permission."
		);
		assert_eq!(
			English.describe(&unwritable, Folders::english()),
			"“2019/a.jpg” (Target) could not be written. No storage space left."
		);
	}

	#[test]
	fn an_unavailable_folder_is_named() {
		let text = English.describe_plain(&Error::FolderUnavailable {
			path: PathBuf::from("/Volumes/NAS/Photos"),
		});

		assert!(text.contains("“/Volumes/NAS/Photos”"), "{text}");
	}

	#[test]
	fn an_unknown_reason_still_shows_the_system_message() {
		let text = English.describe_plain(&Error::Read {
			path: PathBuf::from("/Photos/a.jpg"),
			source: io::Error::other("system detail"),
		});

		assert!(text.ends_with("Unexpected error: system detail."), "{text}");
	}

	#[test]
	fn an_update_problem_names_what_went_wrong() {
		let unwritable = UpdateError::Write {
			source: Arc::new(io::ErrorKind::PermissionDenied.into()),
		};
		let tool = UpdateError::Tool { tool: "ditto" };

		assert_eq!(
			English.describe_update(&unwritable),
			"The app could not be replaced. No permission."
		);
		assert!(English.describe_update(&tool).contains("ditto"));
	}
}
