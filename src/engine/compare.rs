use std::{
	fs::File,
	io::{self, Read},
	path::{Path, PathBuf},
	sync::atomic::{AtomicBool, Ordering},
};

use super::{CHUNK_SIZE, Error, Listing, Progress, Report};

/// How hard to look before calling two files the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
	/// Same size and modification date. Reads no file contents.
	Quick,
	/// Same size and same bytes. Reads every file on both sides.
	Thorough,
}

/// What is different about one path. The order is the order of the result list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
	/// Only in the source. Syncing copies it.
	MissingInTarget,
	/// In both, but not the same file. Syncing replaces the target's.
	Different,
	/// Only in the target. Syncing leaves it alone.
	OnlyInTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffEntry {
	/// Relative path for display and matching (NFC, `/` separated).
	pub path: String,
	pub change: Change,
	/// Size of the file that would be copied, or of the target-only file.
	pub size: u64,
	/// Where the file is, or would be, in the source.
	pub source_file: PathBuf,
	/// Where the file is, or would be, in the target.
	pub target_file: PathBuf,
}

impl DiffEntry {
	/// The folder part of the relative path; empty for the root.
	pub fn folder(&self) -> &str {
		self.path.rsplit_once('/').map_or("", |(folder, _)| folder)
	}
}

/// How much of the tree one finding covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extent {
	File,
	/// A whole folder, with this many files in it and below.
	Folder {
		files: usize,
	},
}

/// One line of the result as a person reads it: a single file, or a whole
/// folder that one side does not have at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
	/// Relative path of the file or folder (NFC, `/` separated).
	pub path: String,
	pub change: Change,
	pub extent: Extent,
	/// Size of the file, or of everything in the folder.
	pub size: u64,
}

/// The outcome of comparing two folders.
#[derive(Debug)]
pub struct Diff {
	pub source: PathBuf,
	pub target: PathBuf,
	/// Every file that is not identical, grouped by `Change`, then by path.
	/// This is what a sync works through.
	pub entries: Vec<DiffEntry>,
	/// The same differences for reading: a folder that one side lacks
	/// entirely is a single line instead of one per file.
	pub findings: Vec<Finding>,
	pub identical: usize,
	/// How many files each side holds, system files aside.
	pub source_files: usize,
	pub target_files: usize,
	/// Files and folders that could not be read and are therefore not judged.
	pub problems: Vec<Error>,
}

impl Diff {
	/// Scans both folders and works out what differs. Reads only, never
	/// writes.
	pub fn between(
		source: &Path,
		target: &Path,
		mode: Mode,
		cancel: &AtomicBool,
		report: Report,
	) -> Result<Self, Error> {
		Self::check_folders(source, target)?;
		let (ours, theirs) = Listing::scan_both(source, target, cancel, report)?;

		let mut diff = Self {
			source: source.to_owned(),
			target: target.to_owned(),
			entries: Vec::new(),
			findings: Vec::new(),
			identical: 0,
			source_files: 0,
			target_files: 0,
			problems: Vec::new(),
		};
		let unverified = diff.classify(ours, theirs, mode);
		diff.verify(unverified, cancel, report)?;

		diff.entries.sort_by(|a, b| (a.change, &a.path).cmp(&(b.change, &b.path)));
		diff.findings.sort_by(|a, b| (a.change, &a.path).cmp(&(b.change, &b.path)));
		Ok(diff)
	}

	/// Checks that the two folders exist and do not overlap.
	pub fn check_folders(source: &Path, target: &Path) -> Result<(), Error> {
		let resolve = |folder: &Path| {
			folder
				.canonicalize()
				.ok()
				.filter(|resolved| resolved.is_dir())
				.ok_or_else(|| Error::FolderUnavailable {
					path: folder.to_owned(),
				})
		};
		let (source, target) = (resolve(source)?, resolve(target)?);

		if source == target {
			Err(Error::SameFolder)
		} else if source.starts_with(&target) || target.starts_with(&source) {
			Err(Error::NestedFolders)
		} else {
			Ok(())
		}
	}

	pub fn count(&self, change: Change) -> usize {
		self.entries.iter().filter(|entry| entry.change == change).count()
	}

	/// The entries a sync would write to the target.
	pub fn to_copy(&self) -> impl Iterator<Item = &DiffEntry> {
		self.entries.iter().filter(|entry| entry.change != Change::OnlyInTarget)
	}

	pub fn bytes_to_copy(&self) -> u64 {
		self.to_copy().map(|entry| entry.size).sum()
	}

	fn entry(
		&self,
		path: String,
		change: Change,
		size: u64,
		in_source: &Path,
		in_target: &Path,
	) -> DiffEntry {
		DiffEntry {
			path,
			change,
			size,
			source_file: self.source.join(in_source),
			target_file: self.target.join(in_target),
		}
	}

	/// Adds a file to the result. `whole_folder` names the folder the other
	/// side lacks entirely, if the file lies in one; such files share one
	/// finding. Files of one folder arrive one after the other.
	fn record(&mut self, entry: DiffEntry, whole_folder: Option<&str>) {
		let Some(folder) = whole_folder else {
			self.findings.push(Finding {
				path: entry.path.clone(),
				change: entry.change,
				extent: Extent::File,
				size: entry.size,
			});
			self.entries.push(entry);
			return;
		};

		match self.findings.last_mut() {
			Some(Finding {
				path,
				change,
				extent: Extent::Folder { files },
				size,
			}) if path == folder && *change == entry.change => {
				*files += 1;
				*size += entry.size;
			},
			_ => self.findings.push(Finding {
				path: folder.to_owned(),
				change: entry.change,
				extent: Extent::Folder { files: 1 },
				size: entry.size,
			}),
		}
		self.entries.push(entry);
	}

	/// Sorts every path of the two listings into this diff. Returns the
	/// same-size pairs whose bytes still have to be read, which only
	/// thorough mode asks for.
	fn classify(
		&mut self,
		mut ours: Listing,
		mut theirs: Listing,
		mode: Mode,
	) -> Vec<DiffEntry> {
		self.source_files = ours.files.len();
		self.target_files = theirs.files.len();
		self.problems.append(&mut ours.problems);
		self.problems.append(&mut theirs.problems);
		let mut unverified = Vec::new();

		for (path, our) in &ours.files {
			let Some(their) = theirs.files.get(path) else {
				let missing = Change::MissingInTarget;
				let entry =
					self.entry(path.clone(), missing, our.size, &our.path, &our.path);
				self.record(entry, theirs.lacks_folder_of(path));
				continue;
			};
			let different = Change::Different;
			let entry =
				self.entry(path.clone(), different, our.size, &our.path, &their.path);
			if our.size != their.size {
				self.record(entry, None);
			} else if mode == Mode::Thorough {
				unverified.push(entry);
			} else if our.same_date_as(their) {
				self.identical += 1;
			} else {
				self.record(entry, None);
			}
		}
		for (path, their) in &theirs.files {
			if ours.files.contains_key(path) {
				continue;
			}
			let only = Change::OnlyInTarget;
			let entry =
				self.entry(path.clone(), only, their.size, &their.path, &their.path);
			self.record(entry, ours.lacks_folder_of(path));
		}
		unverified
	}

	/// Reads every candidate pair and sorts it into identical or different.
	fn verify(
		&mut self,
		candidates: Vec<DiffEntry>,
		cancel: &AtomicBool,
		report: Report,
	) -> Result<(), Error> {
		let total = candidates.len();
		let bytes_total: u64 = candidates.iter().map(|entry| entry.size).sum();
		let mut bytes_before = 0;

		for (done, candidate) in candidates.into_iter().enumerate() {
			let progress = |done, bytes_done| Progress::Verifying {
				done,
				total,
				bytes_done,
				bytes_total,
				folder: candidate.folder().to_owned(),
			};
			report(progress(done, bytes_before));

			let mut bytes_read = 0;
			let equal = Contents::equal(
				&candidate.source_file,
				&candidate.target_file,
				cancel,
				&mut |bytes| {
					bytes_read += bytes;
					report(progress(done, bytes_before + bytes_read));
				},
			);
			bytes_before += candidate.size;
			report(progress(done + 1, bytes_before));

			match equal {
				Ok(true) => self.identical += 1,
				Ok(false) => self.record(candidate, None),
				Err(Error::Cancelled) => return Err(Error::Cancelled),
				Err(problem) => self.problems.push(problem),
			}
		}
		Ok(())
	}
}

/// Byte-for-byte comparison of file contents.
struct Contents;

impl Contents {
	/// Compares two files chunk by chunk and stops at the first difference.
	fn equal(
		a: &Path,
		b: &Path,
		cancel: &AtomicBool,
		on_progress: &mut dyn FnMut(u64),
	) -> Result<bool, Error> {
		let mut file_a = File::open(a).map_err(Error::read(a))?;
		let mut file_b = File::open(b).map_err(Error::read(b))?;
		let mut chunk_a = vec![0; CHUNK_SIZE];
		let mut chunk_b = vec![0; CHUNK_SIZE];

		loop {
			if cancel.load(Ordering::Relaxed) {
				return Err(Error::Cancelled);
			}
			let read_a =
				Self::fill(&mut file_a, &mut chunk_a).map_err(Error::read(a))?;
			let read_b =
				Self::fill(&mut file_b, &mut chunk_b).map_err(Error::read(b))?;
			if chunk_a[..read_a] != chunk_b[..read_b] {
				return Ok(false);
			}
			if read_a == 0 {
				return Ok(true);
			}
			on_progress(read_a as u64);
		}
	}

	/// Reads until the buffer is full or the file ends, so that both files
	/// are always compared in chunks of the same length.
	fn fill(file: &mut File, buffer: &mut [u8]) -> io::Result<usize> {
		let mut filled = 0;
		while filled < buffer.len() {
			match file.read(&mut buffer[filled..]) {
				Ok(0) => break,
				Ok(read) => filled += read,
				Err(error) if error.kind() == io::ErrorKind::Interrupted => {},
				Err(error) => return Err(error),
			}
		}
		Ok(filled)
	}
}

#[cfg(test)]
mod tests {
	use std::{fs, os::unix::fs::PermissionsExt};

	use super::*;
	use crate::engine::tests::{Pair, Recorder};

	impl Diff {
		fn summary(&self) -> Vec<(&str, Change)> {
			self
				.entries
				.iter()
				.map(|entry| (entry.path.as_str(), entry.change))
				.collect()
		}
	}

	#[test]
	fn identical_folders_have_no_differences() {
		let pair = Pair::new();
		pair.in_both("a.jpg", b"one");
		pair.in_both("2019/b.jpg", b"two");

		let diff = pair.compare(Mode::Quick);

		assert!(diff.entries.is_empty());
		assert_eq!(diff.identical, 2);
	}

	#[test]
	fn a_file_only_in_the_source_is_missing_in_the_target() {
		let pair = Pair::new();
		pair.in_source("2019/a.jpg", b"12345");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			diff.entries,
			[DiffEntry {
				path: "2019/a.jpg".into(),
				change: Change::MissingInTarget,
				size: 5,
				source_file: pair.source.join("2019/a.jpg"),
				target_file: pair.target.join("2019/a.jpg"),
			}]
		);
	}

	#[test]
	fn a_file_only_in_the_target_is_only_in_the_target() {
		let pair = Pair::new();
		pair.in_target("alt/a.jpg", b"123");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(diff.summary(), [("alt/a.jpg", Change::OnlyInTarget)]);
		assert_eq!(diff.entries[0].size, 3);
	}

	#[test]
	fn files_of_different_size_are_different() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"long content");
		pair.in_target("a.jpg", b"short");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(diff.summary(), [("a.jpg", Change::Different)]);
		assert_eq!(diff.entries[0].size, 12, "the size shown is what gets copied");
		assert_eq!(diff.identical, 0);
	}

	#[test]
	fn quick_mode_tolerates_dates_two_seconds_apart() {
		let pair = Pair::new();
		Pair::set_modified(&pair.in_source("a.jpg", b"same"), 1_000);
		Pair::set_modified(&pair.in_target("a.jpg", b"same"), 1_002);

		assert_eq!(pair.compare(Mode::Quick).identical, 1);
	}

	#[test]
	fn quick_mode_calls_same_size_files_with_distant_dates_different() {
		let pair = Pair::new();
		Pair::set_modified(&pair.in_source("a.jpg", b"same"), 1_000);
		Pair::set_modified(&pair.in_target("a.jpg", b"same"), 1_003);

		assert_eq!(
			pair.compare(Mode::Quick).summary(),
			[("a.jpg", Change::Different)]
		);
	}

	#[test]
	fn quick_mode_does_not_look_inside_files() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"AAAA");
		pair.in_target("a.jpg", b"BBBB");

		assert_eq!(pair.compare(Mode::Quick).identical, 1);
	}

	#[test]
	fn thorough_mode_finds_changed_bytes_behind_equal_size_and_date() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"AAAA");
		pair.in_target("a.jpg", b"AABA");

		assert_eq!(
			pair.compare(Mode::Thorough).summary(),
			[("a.jpg", Change::Different)]
		);
	}

	#[test]
	fn thorough_mode_accepts_equal_bytes_with_different_dates() {
		let pair = Pair::new();
		Pair::set_modified(&pair.in_source("a.jpg", b"same"), 1_000);
		Pair::set_modified(&pair.in_target("a.jpg", b"same"), 900_000);

		let diff = pair.compare(Mode::Thorough);

		assert!(diff.entries.is_empty());
		assert_eq!(diff.identical, 1);
	}

	#[test]
	fn thorough_mode_compares_files_larger_than_one_chunk() {
		let pair = Pair::new();
		let mut content = vec![7u8; 3 * CHUNK_SIZE + 17];
		pair.in_source("big.mov", &content);
		*content.last_mut().unwrap() = 8;
		pair.in_target("big.mov", &content);

		assert_eq!(
			pair.compare(Mode::Thorough).summary(),
			[("big.mov", Change::Different)]
		);
	}

	#[test]
	fn entries_are_grouped_by_change_then_sorted_by_path() {
		let pair = Pair::new();
		pair.in_target("a-only-target.jpg", b"1");
		pair.in_source("z-missing.jpg", b"1");
		pair.in_source("b-missing.jpg", b"1");
		pair.in_source("c-different.jpg", b"11");
		pair.in_target("c-different.jpg", b"1");

		assert_eq!(
			pair.compare(Mode::Quick).summary(),
			[
				("b-missing.jpg", Change::MissingInTarget),
				("z-missing.jpg", Change::MissingInTarget),
				("c-different.jpg", Change::Different),
				("a-only-target.jpg", Change::OnlyInTarget),
			]
		);
	}

	#[test]
	fn folders_spelled_with_different_unicode_forms_match() {
		let pair = Pair::new();
		pair.in_source("Mu\u{308}ller/a.jpg", b"same");
		pair.in_target("M\u{fc}ller/a.jpg", b"same");

		let diff = pair.compare(Mode::Quick);

		assert!(diff.entries.is_empty());
		assert_eq!(diff.identical, 1);
	}

	#[test]
	fn counts_and_copy_totals_cover_only_what_a_sync_would_write() {
		let pair = Pair::new();
		pair.in_source("missing.jpg", b"123");
		pair.in_source("different.jpg", b"12345");
		pair.in_target("different.jpg", b"1");
		pair.in_target("only-target.jpg", b"1234567");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(diff.count(Change::MissingInTarget), 1);
		assert_eq!(diff.count(Change::Different), 1);
		assert_eq!(diff.count(Change::OnlyInTarget), 1);
		assert_eq!(diff.to_copy().count(), 2);
		assert_eq!(diff.bytes_to_copy(), 8);
	}

	#[test]
	fn an_entry_knows_the_folder_it_is_in() {
		let pair = Pair::new();
		pair.in_source("2019/Urlaub/a.jpg", b"1");
		pair.in_source("b.jpg", b"1");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(diff.entries[0].folder(), "2019/Urlaub");
		assert_eq!(diff.entries[1].folder(), "");
	}

	impl Finding {
		fn folder(path: &str, change: Change, files: usize, size: u64) -> Self {
			Self {
				path: path.into(),
				change,
				extent: Extent::Folder { files },
				size,
			}
		}

		fn file(path: &str, change: Change, size: u64) -> Self {
			Self {
				path: path.into(),
				change,
				extent: Extent::File,
				size,
			}
		}
	}

	#[test]
	fn a_folder_the_target_lacks_entirely_is_a_single_finding() {
		let pair = Pair::new();
		pair.in_both("2019/a.jpg", b"same");
		pair.in_source("2019/Urlaub/b.jpg", b"12");
		pair.in_source("2019/Urlaub/c.jpg", b"123");
		pair.in_source("2019/Urlaub/Tag 1/d.jpg", b"1234");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			diff.findings,
			[Finding::folder(
				"2019/Urlaub",
				Change::MissingInTarget,
				3,
				9
			)]
		);
		assert_eq!(diff.entries.len(), 3, "a sync still copies file by file");
	}

	#[test]
	fn the_outermost_missing_folder_is_the_one_reported() {
		let pair = Pair::new();
		pair.in_source("2019/Urlaub/Tag 1/a.jpg", b"1");
		pair.in_source("2019/Ostern/b.jpg", b"1");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			diff.findings,
			[Finding::folder("2019", Change::MissingInTarget, 2, 2)]
		);
	}

	#[test]
	fn a_file_missing_from_a_folder_the_target_has_is_its_own_finding() {
		let pair = Pair::new();
		pair.in_both("2019/a.jpg", b"same");
		pair.in_source("2019/b.jpg", b"123");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			diff.findings,
			[Finding::file("2019/b.jpg", Change::MissingInTarget, 3)]
		);
	}

	#[test]
	fn files_at_the_top_are_never_summed_up() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");
		pair.in_source("b.jpg", b"1");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			diff.findings,
			[
				Finding::file("a.jpg", Change::MissingInTarget, 1),
				Finding::file("b.jpg", Change::MissingInTarget, 1),
			]
		);
	}

	#[test]
	fn a_folder_only_the_target_has_is_a_single_finding() {
		let pair = Pair::new();
		pair.in_target("alt/Scans/a.png", b"12");
		pair.in_target("alt/Scans/b.png", b"12");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			diff.findings,
			[Finding::folder("alt", Change::OnlyInTarget, 2, 4)]
		);
	}

	#[test]
	fn a_folder_with_similar_name_does_not_hide_a_missing_one() {
		let pair = Pair::new();
		pair.in_both("Urlaub 2019/a.jpg", b"same");
		pair.in_source("Urlaub/b.jpg", b"1");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			diff.findings,
			[Finding::folder("Urlaub", Change::MissingInTarget, 1, 1)]
		);
	}

	#[test]
	fn findings_are_grouped_by_change_then_sorted_by_path() {
		let pair = Pair::new();
		pair.in_target("alt/a.png", b"1");
		pair.in_source("neu/a.jpg", b"1");
		pair.in_source("b-missing.jpg", b"1");
		pair.in_source("c-different.jpg", b"11");
		pair.in_target("c-different.jpg", b"1");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			diff.findings,
			[
				Finding::file("b-missing.jpg", Change::MissingInTarget, 1),
				Finding::folder("neu", Change::MissingInTarget, 1, 1),
				Finding::file("c-different.jpg", Change::Different, 2),
				Finding::folder("alt", Change::OnlyInTarget, 1, 1),
			]
		);
	}

	#[test]
	fn differences_found_by_reading_files_are_findings_too() {
		let pair = Pair::new();
		pair.in_source("2019/a.jpg", b"AAAA");
		pair.in_target("2019/a.jpg", b"AABA");

		let diff = pair.compare(Mode::Thorough);

		assert_eq!(
			diff.findings,
			[Finding::file("2019/a.jpg", Change::Different, 4)]
		);
	}

	#[test]
	fn the_diff_knows_how_many_files_each_side_holds() {
		let pair = Pair::new();
		pair.in_both("a.jpg", b"1");
		pair.in_source("b.jpg", b"1");
		pair.in_source("c.jpg", b"1");
		pair.in_target("d.jpg", b"1");
		pair.in_source(".DS_Store", b"1");

		let diff = pair.compare(Mode::Quick);

		assert_eq!((diff.source_files, diff.target_files), (3, 2));
	}

	#[test]
	fn the_diff_remembers_both_roots() {
		let pair = Pair::new();

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			(diff.source, diff.target),
			(pair.source.clone(), pair.target.clone())
		);
	}

	#[test]
	fn unreadable_folders_are_carried_into_the_diff_as_problems() {
		let pair = Pair::new();
		pair.in_both("a.jpg", b"1");
		pair.in_source("gesperrt/b.jpg", b"1");
		let locked = pair.source.join("gesperrt");
		fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

		let diff = pair.compare(Mode::Quick);
		fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

		assert!(matches!(
			&diff.problems[..],
			[Error::Read { path, .. }] if *path == locked
		));
		assert_eq!(diff.identical, 1);
	}

	#[test]
	fn a_file_that_cannot_be_verified_is_a_problem_and_not_called_identical() {
		let pair = Pair::new();
		let unreadable = pair.in_source("a.jpg", b"same");
		pair.in_target("a.jpg", b"same");
		fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000))
			.unwrap();

		let diff = pair.compare(Mode::Thorough);

		assert!(matches!(
			&diff.problems[..],
			[Error::Read { path, .. }] if *path == unreadable
		));
		assert_eq!(diff.identical, 0);
		assert!(diff.entries.is_empty());
	}

	#[test]
	fn thorough_mode_reports_the_folder_being_verified() {
		let pair = Pair::new();
		pair.in_both("2019/Urlaub/a.jpg", b"1234");
		let recorder = Recorder::default();

		Diff::between(
			&pair.source,
			&pair.target,
			Mode::Thorough,
			&AtomicBool::new(false),
			&|progress| recorder.record(progress),
		)
		.unwrap();

		let last_verifying = recorder
			.events()
			.into_iter()
			.rfind(|event| matches!(event, Progress::Verifying { .. }));
		assert_eq!(
			last_verifying,
			Some(Progress::Verifying {
				done: 1,
				total: 1,
				bytes_done: 4,
				bytes_total: 4,
				folder: "2019/Urlaub".into(),
			})
		);
	}

	#[test]
	fn stops_when_cancelled() {
		let pair = Pair::new();
		pair.in_both("a.jpg", b"1");

		let result = Diff::between(
			&pair.source,
			&pair.target,
			Mode::Quick,
			&AtomicBool::new(true),
			&Recorder::ignore,
		);

		assert!(matches!(result, Err(Error::Cancelled)));
	}

	#[test]
	fn a_missing_folder_is_unavailable() {
		let pair = Pair::new();
		let missing = pair.beside("not-mounted");

		let error = Diff::check_folders(&pair.source, &missing).unwrap_err();

		assert!(
			matches!(error, Error::FolderUnavailable { path } if path == missing)
		);
	}

	#[test]
	fn the_same_folder_twice_is_rejected() {
		let pair = Pair::new();

		assert!(matches!(
			Diff::check_folders(&pair.source, &pair.source),
			Err(Error::SameFolder)
		));
	}

	#[test]
	fn a_folder_inside_the_other_is_rejected_either_way_round() {
		let pair = Pair::new();
		let inner = pair.source.join("inner");
		fs::create_dir(&inner).unwrap();

		assert!(matches!(
			Diff::check_folders(&pair.source, &inner),
			Err(Error::NestedFolders)
		));
		assert!(matches!(
			Diff::check_folders(&inner, &pair.source),
			Err(Error::NestedFolders)
		));
	}

	#[test]
	fn sibling_folders_with_a_shared_name_prefix_are_fine() {
		let pair = Pair::new();
		let sibling = pair.beside("source-backup");
		fs::create_dir(&sibling).unwrap();

		assert!(Diff::check_folders(&pair.source, &sibling).is_ok());
	}

	#[test]
	fn comparing_refuses_overlapping_folders() {
		let pair = Pair::new();

		let result = Diff::between(
			&pair.source,
			&pair.source,
			Mode::Quick,
			&AtomicBool::new(false),
			&Recorder::ignore,
		);

		assert!(matches!(result, Err(Error::SameFolder)));
	}
}
