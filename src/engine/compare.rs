use std::{
	fs::File,
	io::{self, Read},
	mem,
	path::{Path, PathBuf},
};

use super::{
	CHUNK_SIZE, Error, Listing, Progress, Watch, alias::Alias, progress::Tally,
};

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

impl Change {
	/// True when a sync writes such a file to the target.
	pub fn is_copied(self) -> bool {
		self != Self::OnlyInTarget
	}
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

/// One line of the result as a person reads it: a single file, or a whole
/// folder that one side does not have at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
	/// Relative path of the file or folder (NFC, `/` separated).
	pub path: String,
	pub change: Change,
	/// True for a whole folder one side lacks, false for a single file.
	pub whole_folder: bool,
	/// Size of the file, or of everything in the folder.
	pub size: u64,
	/// The file, or every file in the folder and below, sorted by path.
	/// This is what a sync works through.
	pub files: Vec<DiffEntry>,
	/// Whether a sync copies it. Everything is selected until the user
	/// leaves something out.
	pub selected: bool,
}

/// The outcome of comparing two folders.
#[derive(Debug, Default)]
pub struct Diff {
	pub source: PathBuf,
	pub target: PathBuf,
	/// Everything that is not identical, grouped by `Change`, then by path.
	/// A folder that one side lacks entirely is a single finding instead of
	/// one per file.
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
		watch: Watch,
	) -> Result<Self, Error> {
		Self::check_folders(source, target)?;
		let (ours, theirs) = Listing::scan_both(source, target, watch)?;

		let mut diff = Self {
			source: source.to_owned(),
			target: target.to_owned(),
			..Self::default()
		};
		let unverified = diff.classify(ours, theirs, mode);
		diff.verify(unverified, watch)?;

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

	/// How many files differ in this way.
	pub fn count(&self, change: Change) -> usize {
		self
			.findings
			.iter()
			.filter(|finding| finding.change == change)
			.map(|finding| finding.files.len())
			.sum()
	}

	/// The findings a sync would act on: what the source has to give, minus
	/// what the user left out.
	fn chosen(&self) -> impl Iterator<Item = &Finding> {
		self
			.findings
			.iter()
			.filter(|finding| finding.selected && finding.change.is_copied())
	}

	/// The files a sync would write to the target.
	pub fn to_copy(&self) -> impl Iterator<Item = &DiffEntry> {
		self.chosen().flat_map(|finding| &finding.files)
	}

	/// True when the comparison found something a sync could copy, selected
	/// or not.
	pub fn offers_copies(&self) -> bool {
		self.findings.iter().any(|finding| finding.change.is_copied())
	}

	pub fn files_to_copy(&self) -> usize {
		self.chosen().map(|finding| finding.files.len()).sum()
	}

	pub fn bytes_to_copy(&self) -> u64 {
		self.chosen().map(|finding| finding.size).sum()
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
		match (whole_folder, self.findings.last_mut()) {
			(Some(folder), Some(finding))
				if finding.whole_folder
					&& finding.path == folder
					&& finding.change == entry.change =>
			{
				finding.size += entry.size;
				finding.files.push(entry);
			},
			_ => self.findings.push(Finding {
				path: whole_folder.unwrap_or(&entry.path).to_owned(),
				change: entry.change,
				whole_folder: whole_folder.is_some(),
				size: entry.size,
				files: vec![entry],
				selected: true,
			}),
		}
	}

	/// Takes in a pair of files that are not the same. Two Finder aliases
	/// never are, and still count as identical when the one in the target
	/// is what a copy of the one in the source would be.
	fn differs(&mut self, pair: DiffEntry) {
		let aliases = Alias::correspond(
			&pair.source_file,
			&pair.target_file,
			&self.source,
			&self.target,
		);
		match aliases {
			true => self.identical += 1,
			false => self.record(pair, None),
		}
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
				self.differs(entry);
			} else if mode == Mode::Thorough {
				unverified.push(entry);
			} else if our.same_date_as(their) {
				self.identical += 1;
			} else {
				self.differs(entry);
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
		watch: Watch,
	) -> Result<(), Error> {
		let bytes_total = candidates.iter().map(|entry| entry.size).sum();
		let mut tally =
			Tally::new(watch, Progress::Verifying, candidates.len(), bytes_total);

		for candidate in candidates {
			tally.begin(candidate.folder());
			let equal = Contents::equal(
				&candidate.source_file,
				&candidate.target_file,
				&mut tally,
			);
			tally.end(candidate.size);

			match equal {
				Ok(true) => self.identical += 1,
				Ok(false) => self.differs(candidate),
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
	///
	/// The bytes of a Finder alias are not all of it. Where `a` is an alias
	/// and `b` merely holds the same bytes, the two are not equal.
	fn equal(a: &Path, b: &Path, tally: &mut Tally) -> Result<bool, Error> {
		let mut file_a = File::open(a).map_err(Error::read(a))?;
		let mut file_b = File::open(b).map_err(Error::read(b))?;
		let mut chunk_a = vec![0; CHUNK_SIZE];
		let mut chunk_b = vec![0; CHUNK_SIZE];
		let mut at_start = true;

		loop {
			tally.watch.proceed()?;
			let read_a =
				Self::fill(&mut file_a, &mut chunk_a).map_err(Error::read(a))?;
			let read_b =
				Self::fill(&mut file_b, &mut chunk_b).map_err(Error::read(b))?;
			if chunk_a[..read_a] != chunk_b[..read_b] {
				return Ok(false);
			}
			if mem::take(&mut at_start) && Alias::stripped(a, b, &chunk_a[..read_a]) {
				return Ok(false);
			}
			if read_a == 0 {
				return Ok(true);
			}
			tally.add(read_a as u64);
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
	use crate::engine::{
		Transfer,
		tests::{Pair, Recorder},
	};

	/// A finding in brief: its path, its change, how many files a whole
	/// folder holds, and its size.
	type Line<'a> = (&'a str, Change, Option<usize>, u64);

	impl Diff {
		fn entries(&self) -> Vec<&DiffEntry> {
			self.findings.iter().flat_map(|finding| &finding.files).collect()
		}

		fn summary(&self) -> Vec<(&str, Change)> {
			self
				.entries()
				.into_iter()
				.map(|entry| (entry.path.as_str(), entry.change))
				.collect()
		}

		fn lines(&self) -> Vec<Line<'_>> {
			self
				.findings
				.iter()
				.map(|finding| {
					let files = finding.whole_folder.then_some(finding.files.len());
					(finding.path.as_str(), finding.change, files, finding.size)
				})
				.collect()
		}
	}

	#[test]
	fn identical_folders_have_no_differences() {
		let pair = Pair::new();
		pair.in_both("a.jpg", b"one");
		pair.in_both("2019/b.jpg", b"two");

		let diff = pair.compare(Mode::Quick);

		assert!(diff.entries().is_empty());
		assert_eq!(diff.identical, 2);
	}

	#[test]
	fn a_file_only_in_the_source_is_missing_in_the_target() {
		let pair = Pair::new();
		pair.in_source("2019/a.jpg", b"12345");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			diff.entries(),
			[&DiffEntry {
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
		assert_eq!(diff.entries()[0].size, 3);
	}

	#[test]
	fn files_of_different_size_are_different() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"long content");
		pair.in_target("a.jpg", b"short");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(diff.summary(), [("a.jpg", Change::Different)]);
		assert_eq!(
			diff.entries()[0].size,
			12,
			"the size shown is what gets copied"
		);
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

		assert!(diff.entries().is_empty());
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

		assert!(diff.entries().is_empty());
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
	fn everything_is_selected_after_a_comparison() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");
		pair.in_source("neu/b.jpg", b"1");

		let diff = pair.compare(Mode::Quick);

		assert!(diff.findings.iter().all(|finding| finding.selected));
	}

	#[test]
	fn what_is_left_out_does_not_count_towards_the_copy() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"123");
		pair.in_source("neu/b.jpg", b"12345");
		pair.in_source("neu/tief/c.jpg", b"1");
		let mut diff = pair.compare(Mode::Quick);

		diff.findings[1].selected = false;

		assert_eq!(
			diff.lines()[1],
			Finding::folder("neu", Change::MissingInTarget, 2, 6)
		);
		assert_eq!((diff.files_to_copy(), diff.bytes_to_copy()), (1, 3));
		assert_eq!(diff.to_copy().count(), 1);
		assert_eq!(diff.count(Change::MissingInTarget), 3, "it is still missing");
	}

	#[test]
	fn leaving_out_everything_leaves_nothing_to_copy_but_something_on_offer() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"123");
		let mut diff = pair.compare(Mode::Quick);

		diff.findings[0].selected = false;

		assert_eq!(diff.files_to_copy(), 0);
		assert!(diff.offers_copies());
	}

	#[test]
	fn files_only_in_the_target_are_nothing_to_offer() {
		let pair = Pair::new();
		pair.in_target("alt/a.jpg", b"123");

		assert!(!pair.compare(Mode::Quick).offers_copies());
	}

	#[test]
	fn aliases_to_the_same_place_in_their_own_folders_are_identical() {
		let pair = Pair::new();
		let original = pair.in_source("Arbeiten/a.jpg", b"1");
		pair.alias_in_source("alias", &original);
		pair.sync();
		// However the two files themselves compare.
		Pair::set_modified(&pair.target.join("alias"), 900_000);

		for mode in [Mode::Quick, Mode::Thorough] {
			let diff = pair.compare(mode);

			assert_eq!(diff.lines(), [], "{mode:?}");
			assert_eq!(diff.identical, 2, "{mode:?}");
		}
	}

	#[test]
	fn aliases_that_stayed_as_they_were_are_identical() {
		let pair = Pair::new();
		let elsewhere = Pair::write(&pair.beside("elsewhere"), "a.jpg", b"1");
		let gone = pair.in_source("gone.jpg", b"1");
		pair.alias_in_source("outside", &elsewhere);
		pair.alias_in_source("broken", &gone);
		fs::remove_file(gone).unwrap();
		pair.sync();

		assert_eq!(pair.compare(Mode::Thorough).lines(), []);
	}

	#[test]
	fn an_alias_that_points_back_into_the_source_differs_once_it_need_not() {
		let pair = Pair::new();
		let original = pair.in_source("Arbeiten/a.jpg", b"1");
		pair.alias_in_source("alias", &original);
		let mut first = pair.compare(Mode::Quick);
		first.findings[0].selected = false;
		first.sync(Watch::idle()).unwrap();
		pair.in_target("Arbeiten/a.jpg", b"1");

		let diff = pair.compare(Mode::Thorough);

		assert_eq!(diff.summary(), [("alias", Change::Different)]);
	}

	#[test]
	fn a_thorough_check_finds_an_alias_that_arrived_as_plain_bytes() {
		let pair = Pair::new();
		let original = pair.in_source("a.jpg", b"1");
		let alias = pair.alias_in_source("alias", &original);
		pair.in_target("a.jpg", b"1");
		// What a plain copy leaves: every byte, but not the flag beside them.
		pair.in_target("alias", &fs::read(alias).unwrap());

		let diff = pair.compare(Mode::Thorough);

		assert_eq!(diff.summary(), [("alias", Change::Different)]);
		assert_eq!(diff.identical, 1);
	}

	#[test]
	fn a_file_in_place_of_an_alias_is_different() {
		let pair = Pair::new();
		let original = pair.in_source("a.jpg", b"1");
		pair.alias_in_source("alias", &original);
		pair.in_target("a.jpg", b"1");
		pair.in_target("alias", b"not an alias at all");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(diff.summary(), [("alias", Change::Different)]);
	}

	#[test]
	fn an_entry_knows_the_folder_it_is_in() {
		let pair = Pair::new();
		pair.in_source("2019/Urlaub/a.jpg", b"1");
		pair.in_source("b.jpg", b"1");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(diff.entries()[0].folder(), "2019/Urlaub");
		assert_eq!(diff.entries()[1].folder(), "");
	}

	impl Finding {
		fn folder(path: &str, change: Change, files: usize, size: u64) -> Line<'_> {
			(path, change, Some(files), size)
		}

		fn file(path: &str, change: Change, size: u64) -> Line<'_> {
			(path, change, None, size)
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
			diff.lines(),
			[Finding::folder(
				"2019/Urlaub",
				Change::MissingInTarget,
				3,
				9
			)]
		);
		assert_eq!(diff.entries().len(), 3, "a sync still copies file by file");
	}

	#[test]
	fn the_outermost_missing_folder_is_the_one_reported() {
		let pair = Pair::new();
		pair.in_source("2019/Urlaub/Tag 1/a.jpg", b"1");
		pair.in_source("2019/Ostern/b.jpg", b"1");

		let diff = pair.compare(Mode::Quick);

		assert_eq!(
			diff.lines(),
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
			diff.lines(),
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
			diff.lines(),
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
			diff.lines(),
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
			diff.lines(),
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
			diff.lines(),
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
			diff.lines(),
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
		assert!(diff.entries().is_empty());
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
			Watch::reporting(&|progress| recorder.record(progress)),
		)
		.unwrap();

		let last_verifying = recorder
			.events()
			.into_iter()
			.rfind(|event| matches!(event, Progress::Verifying(_)));
		assert_eq!(
			last_verifying,
			Some(Progress::Verifying(Transfer {
				done: 1,
				total: 1,
				bytes_done: 4,
				bytes_total: 4,
				folder: "2019/Urlaub".into(),
			}))
		);
	}

	#[test]
	fn stops_when_cancelled() {
		let pair = Pair::new();
		pair.in_both("a.jpg", b"1");

		let result =
			Diff::between(&pair.source, &pair.target, Mode::Quick, Watch::stopped());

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

		let result =
			Diff::between(&pair.source, &pair.source, Mode::Quick, Watch::idle());

		assert!(matches!(result, Err(Error::SameFolder)));
	}
}
