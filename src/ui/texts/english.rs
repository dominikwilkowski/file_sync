use std::{io, path::Path, time::Duration};

use super::{Folders, Language, Numbers};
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

	fn no_folder(&self) -> &'static str {
		"No folder chosen"
	}

	fn choose_folder(&self) -> &'static str {
		"Choose folder"
	}

	fn change_folder(&self) -> &'static str {
		"Change"
	}

	fn not_connected(&self) -> &'static str {
		"Drive not connected"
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

	fn top_folder(&self) -> &'static str {
		"top folder"
	}

	fn compare(&self) -> &'static str {
		"Compare"
	}

	fn compare_again(&self) -> &'static str {
		"Compare again"
	}

	fn compare_thoroughly(&self) -> &'static str {
		"Check thoroughly"
	}

	fn cancel(&self) -> &'static str {
		"Cancel"
	}

	fn copy(&self) -> &'static str {
		"Copy"
	}

	fn quit(&self) -> &'static str {
		"Quit"
	}

	fn copy_button(&self, files: usize, bytes: u64) -> String {
		format!("Copy {} ({})", self.files(files), self.size(bytes))
	}

	fn hint_choose_both(&self) -> &'static str {
		"Please choose both folders first."
	}

	fn hint_connect(&self) -> &'static str {
		"Please connect the drive first. After that, things carry on here by \
		 themselves."
	}

	fn hint_modes(&self) -> &'static str {
		"“Compare” checks the name, size and date of every file. “Check \
		 thoroughly” also reads every file completely and takes several hours \
		 on large folders."
	}

	fn reading_folders(&self) -> &'static str {
		"Reading folders"
	}

	fn checking_files(&self) -> &'static str {
		"Checking files thoroughly"
	}

	fn copying_files(&self) -> &'static str {
		"Copying files"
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

	fn remaining(&self, time: Duration) -> String {
		let minutes = time.as_secs().div_ceil(60);
		match minutes {
			_ if time.as_secs() < 60 => "less than a minute left".into(),
			1 => "about 1 minute left".into(),
			2..90 => format!("about {minutes} minutes left"),
			_ => format!("about {} hours left", (minutes + 30) / 60),
		}
	}

	fn identical(&self) -> &'static str {
		"Identical"
	}

	fn identical_status(&self) -> &'static str {
		"Identical: nothing to do"
	}

	fn all_identical(&self) -> &'static str {
		"Everything matches"
	}

	fn all_identical_detail(&self) -> &'static str {
		"Both folders contain the same files."
	}

	fn nothing_missing(&self) -> &'static str {
		"Nothing is missing in the target"
	}

	fn nothing_missing_detail(&self) -> &'static str {
		"Every file of the source is in the target. The target holds \
		 additional files, which stay as they are."
	}

	fn files(&self, number: usize) -> String {
		match number {
			1 => "1 file".into(),
			_ => format!("{} files", self.count(number)),
		}
	}

	fn change(&self, change: Change) -> &'static str {
		match change {
			Change::MissingInTarget => "Missing in target",
			Change::Different => "Different",
			Change::OnlyInTarget => "Only in target",
		}
	}

	fn effect(&self, change: Change) -> &'static str {
		match change {
			Change::MissingInTarget => "will be copied to the target",
			Change::Different => "will be replaced in the target",
			Change::OnlyInTarget => "stays as it is",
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

	fn nothing_deleted(&self) -> &'static str {
		"Nothing was deleted in the target."
	}

	fn not_copied(&self, files: usize) -> String {
		format!("{} could not be copied:", self.files(files))
	}

	fn failed(&self) -> &'static str {
		"That did not work"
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
				self.reason(source)
			),
			Error::Write { path, source } => format!(
				"{} could not be written. {}",
				self.place(path, folders),
				self.reason(source)
			),
			Error::Cancelled => "The operation was cancelled.".into(),
		}
	}

	fn reason(&self, error: &io::Error) -> String {
		use io::ErrorKind::*;
		match error.kind() {
			PermissionDenied => "No permission.".into(),
			NotFound => "The file is no longer there.".into(),
			StorageFull | QuotaExceeded => "No storage space left.".into(),
			ReadOnlyFilesystem => "The drive is read-only.".into(),
			InvalidFilename => "The file name is not allowed on this drive.".into(),
			TimedOut | NotConnected | ConnectionReset | ConnectionAborted
			| NetworkDown | NetworkUnreachable | HostUnreachable | BrokenPipe => {
				"The connection to the drive was interrupted.".into()
			},
			_ => format!("Unexpected error: {error}."),
		}
	}

	fn about(&self, app: &str) -> String {
		format!("About {app}")
	}

	fn version(&self, version: Version) -> String {
		format!("Version {version}")
	}

	fn check_for_updates(&self) -> &'static str {
		"Check for updates"
	}

	fn checking_for_updates(&self) -> &'static str {
		"Checking for updates…"
	}

	fn up_to_date(&self) -> &'static str {
		"This is the latest version."
	}

	fn update_available(&self, version: Version) -> String {
		format!("Version {version} is available")
	}

	fn update_now(&self) -> &'static str {
		"Update"
	}

	fn download_update(&self) -> &'static str {
		"Download"
	}

	fn update_later(&self) -> &'static str {
		"Later"
	}

	fn installing_update(&self, version: Version) -> String {
		format!("Installing version {version}…")
	}

	fn update_waits(&self) -> &'static str {
		"Possible once the running work has finished."
	}

	fn update_failed(&self) -> &'static str {
		"The update did not work"
	}

	fn try_again(&self) -> &'static str {
		"Try again"
	}

	fn describe_update(&self, error: &UpdateError) -> String {
		match error {
			UpdateError::Unreachable(_) => {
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
			UpdateError::Write { source, .. } => {
				format!("The app could not be replaced. {}", self.reason(source))
			},
			UpdateError::Tool { tool } => {
				format!("A step of the installation failed ({tool}).")
			},
		}
	}
}

#[cfg(test)]
mod tests {
	use std::path::PathBuf;

	use super::*;

	impl English {
		/// Describes an error when no folders are chosen.
		fn describe_plain(&self, error: &Error) -> String {
			self.describe(error, Folders::default())
		}

		fn describe_io(&self, kind: io::ErrorKind) -> String {
			self.describe_plain(&Error::Read {
				path: PathBuf::from("/Photos/a.jpg"),
				source: io::Error::new(kind, "system detail"),
			})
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
	fn is_what_english_systems_ask_for() {
		assert_eq!(English.code(), "en");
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
	fn the_buttons_are_in_english() {
		assert_eq!(English.choose_folder(), "Choose folder");
		assert_eq!(English.change_folder(), "Change");
		assert_eq!(English.compare(), "Compare");
		assert_eq!(English.compare_again(), "Compare again");
		assert_eq!(English.compare_thoroughly(), "Check thoroughly");
		assert_eq!(English.cancel(), "Cancel");
		assert_eq!(English.copy(), "Copy");
		assert_eq!(English.quit(), "Quit");
	}

	#[test]
	fn the_two_sides_say_which_is_read_and_which_is_written() {
		assert_eq!(English.side(Side::Source), "Source");
		assert_eq!(English.side(Side::Target), "Target");
		assert_eq!(English.role(Side::Source), "read only");
		assert_eq!(English.role(Side::Target), "write only");
	}

	#[test]
	fn the_chosen_folder_itself_has_a_name() {
		assert_eq!(English.folder(""), "top folder");
		assert_eq!(English.folder("2019/Holiday"), "2019/Holiday");
		assert_eq!(English.reading(Side::Target, ""), "Target: top folder");
		assert_eq!(English.current_folder("2019"), "Folder: 2019");
	}

	#[test]
	fn progress_is_told_in_whole_sentences() {
		assert_eq!(English.reading_folders(), "Reading folders");
		assert_eq!(English.checking_files(), "Checking files thoroughly");
		assert_eq!(English.copying_files(), "Copying files");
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
	fn time_remaining_is_given_in_round_minutes_or_hours() {
		let seconds = Duration::from_secs;

		assert_eq!(English.remaining(seconds(20)), "less than a minute left");
		assert_eq!(English.remaining(seconds(60)), "about 1 minute left");
		assert_eq!(English.remaining(seconds(200)), "about 4 minutes left");
		assert_eq!(English.remaining(seconds(89 * 60)), "about 89 minutes left");
		assert_eq!(English.remaining(seconds(100 * 60)), "about 2 hours left");
	}

	#[test]
	fn every_group_has_a_name_and_says_what_a_sync_does_with_it() {
		assert_eq!(English.identical(), "Identical");
		assert_eq!(English.identical_status(), "Identical: nothing to do");
		assert_eq!(
			English.status(Change::MissingInTarget),
			"Missing in target: will be copied to the target"
		);
		assert_eq!(
			English.status(Change::Different),
			"Different: will be replaced in the target"
		);
		assert_eq!(
			English.status(Change::OnlyInTarget),
			"Only in target: stays as it is"
		);
		assert_eq!(English.whole_folder(1_234), "whole folder, 1,234 files");
	}

	#[test]
	fn a_comparison_that_finds_nothing_to_do_says_so() {
		assert_eq!(English.all_identical(), "Everything matches");
		assert!(English.all_identical_detail().contains("the same files"));
		assert_eq!(English.nothing_missing(), "Nothing is missing in the target");
		assert!(English.nothing_missing_detail().contains("stay as they are"));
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
		assert_eq!(English.nothing_deleted(), "Nothing was deleted in the target.");
		assert_eq!(English.not_copied(3), "3 files could not be copied:");
		assert_eq!(English.more(12), "and 12 more");
		assert!(English.unreadable(4).starts_with("4 folders or files could not"));
		assert!(English.unreadable(1).starts_with("1 folder or file could not"));
	}

	#[test]
	fn hints_explain_what_is_needed_next() {
		assert!(English.no_folder().contains("No folder"));
		assert!(English.not_connected().contains("not connected"));
		assert!(English.hint_choose_both().contains("both folders"));
		assert!(English.hint_connect().contains("connect the drive"));
		assert!(English.hint_modes().contains("“Check thoroughly”"));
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
	fn folder_problems_are_explained() {
		let unavailable = English.describe_plain(&Error::FolderUnavailable {
			path: PathBuf::from("/Volumes/NAS/Photos"),
		});

		assert!(unavailable.contains("“/Volumes/NAS/Photos”"), "{unavailable}");
		assert!(unavailable.contains("cannot be reached"), "{unavailable}");
		assert!(unavailable.contains("drive connected"), "{unavailable}");
		assert!(
			English.describe_plain(&Error::SameFolder).contains("the same folder")
		);
		assert!(
			English
				.describe_plain(&Error::NestedFolders)
				.contains("inside the other")
		);
		assert!(English.describe_plain(&Error::Cancelled).contains("cancelled"));
		assert_eq!(English.failed(), "That did not work");
	}

	#[test]
	fn a_dropped_connection_is_explained_as_such() {
		for kind in [
			io::ErrorKind::TimedOut,
			io::ErrorKind::NotConnected,
			io::ErrorKind::NetworkDown,
		] {
			assert!(English.describe_io(kind).contains("connection"), "{kind:?}");
		}
	}

	#[test]
	fn an_unknown_reason_still_shows_the_system_message() {
		let text = English.describe_io(io::ErrorKind::Other);

		assert!(text.contains("Unexpected error: system detail"), "{text}");
	}

	#[test]
	fn the_about_window_is_worded_in_english() {
		assert_eq!(English.about("file_sync"), "About file_sync");
		assert_eq!(English.version(Version::of(1, 2, 3)), "Version 1.2.3");
		assert_eq!(English.check_for_updates(), "Check for updates");
		assert_eq!(English.checking_for_updates(), "Checking for updates…");
		assert_eq!(English.up_to_date(), "This is the latest version.");
	}

	#[test]
	fn an_update_is_offered_in_english() {
		assert_eq!(
			English.update_available(Version::of(1, 2, 0)),
			"Version 1.2.0 is available"
		);
		assert_eq!(English.update_now(), "Update");
		assert_eq!(English.download_update(), "Download");
		assert_eq!(English.update_later(), "Later");
		assert_eq!(
			English.installing_update(Version::of(1, 2, 0)),
			"Installing version 1.2.0…"
		);
		assert!(English.update_waits().contains("running work"));
		assert_eq!(English.update_failed(), "The update did not work");
		assert_eq!(English.try_again(), "Try again");
	}

	#[test]
	fn every_update_problem_is_explained() {
		let unreachable = UpdateError::Unreachable("dns".into());
		let unwritable = UpdateError::Write {
			path: PathBuf::from("/Applications/file_sync.app"),
			source: io::ErrorKind::PermissionDenied.into(),
		};
		let tool = UpdateError::Tool { tool: "ditto" };

		assert!(
			English.describe_update(&unreachable).contains("internet connection")
		);
		assert!(
			English
				.describe_update(&UpdateError::BadResponse)
				.contains("unexpected answer")
		);
		assert!(
			English
				.describe_update(&UpdateError::NotInstallable)
				.contains("download the new version")
		);
		assert!(
			English
				.describe_update(&UpdateError::Untrusted)
				.contains("not from the publisher")
		);
		assert_eq!(
			English.describe_update(&unwritable),
			"The app could not be replaced. No permission."
		);
		assert!(English.describe_update(&tool).contains("ditto"));
	}
}
