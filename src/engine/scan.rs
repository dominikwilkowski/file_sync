use std::{
	collections::BTreeMap,
	io,
	ops::Bound,
	path::{Path, PathBuf},
	sync::atomic::{AtomicBool, Ordering},
	thread,
	time::{Duration, SystemTime},
};

use unicode_normalization::UnicodeNormalization;
use walkdir::{DirEntry, WalkDir};

use super::{Error, Progress, Report, Side, SystemFiles};

/// One file found by a scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInfo {
	/// Path relative to the scanned root, spelled exactly as on disk.
	pub path: PathBuf,
	pub size: u64,
	pub modified: SystemTime,
}

impl FileInfo {
	/// NAS file systems round modification dates, some to two seconds.
	const DATE_TOLERANCE: Duration = Duration::from_secs(2);

	fn read(entry: &DirEntry, relative: &Path) -> io::Result<Self> {
		let metadata = entry.metadata()?;
		Ok(Self {
			path: relative.to_owned(),
			size: metadata.len(),
			modified: metadata.modified()?,
		})
	}

	/// True when both files were last modified at the same moment, give or
	/// take the rounding of the file systems involved.
	pub fn same_date_as(&self, other: &Self) -> bool {
		let apart = self
			.modified
			.duration_since(other.modified)
			.unwrap_or_else(|earlier| earlier.duration());
		apart <= Self::DATE_TOLERANCE
	}
}

/// Every file below a root, keyed by its relative path in Unicode NFC form
/// with `/` separators, so that two listings can be matched even when the
/// two file systems spell accented names differently.
#[derive(Debug, Default)]
pub struct Listing {
	pub files: BTreeMap<String, FileInfo>,
	/// Folders and files that could not be read. The scan carries on past them.
	pub problems: Vec<Error>,
}

impl Listing {
	/// Walks `root` and lists its files, skipping system files and symlinks.
	pub fn scan(
		root: &Path,
		side: Side,
		cancel: &AtomicBool,
		report: Report,
	) -> Result<Self, Error> {
		if !root.is_dir() {
			return Err(Error::FolderUnavailable {
				path: root.to_owned(),
			});
		}

		let mut listing = Self::default();
		let entries = WalkDir::new(root).into_iter().filter_entry(|entry| {
			let name = entry.file_name().to_string_lossy();
			entry.depth() == 0 || !SystemFiles::contains(&name)
		});

		for entry in entries {
			if cancel.load(Ordering::Relaxed) {
				return Err(Error::Cancelled);
			}
			let entry = match entry {
				Ok(entry) => entry,
				// An unreadable root must not look like an empty folder.
				Err(error) if error.depth() == 0 => {
					return Err(Error::walk(root, error));
				},
				Err(error) => {
					listing.problems.push(Error::walk(root, error));
					continue;
				},
			};
			let relative = entry
				.path()
				.strip_prefix(root)
				.expect("walked paths lie below the root");

			if entry.file_type().is_dir() {
				report(Progress::Scanning {
					side,
					files: listing.files.len(),
					folder: Self::key(relative),
				});
			} else if entry.file_type().is_file() {
				match FileInfo::read(&entry, relative) {
					Ok(info) => {
						listing.files.insert(Self::key(relative), info);
					},
					Err(source) => listing.problems.push(Error::Read {
						path: entry.into_path(),
						source,
					}),
				}
			}
		}
		Ok(listing)
	}

	/// Scans the two folders at the same time; they are usually different
	/// drives, so neither waits for the other.
	pub fn scan_both(
		source: &Path,
		target: &Path,
		cancel: &AtomicBool,
		report: Report,
	) -> Result<(Self, Self), Error> {
		let (ours, theirs) = thread::scope(|scope| {
			let theirs =
				scope.spawn(|| Self::scan(target, Side::Target, cancel, report));
			let ours = Self::scan(source, Side::Source, cancel, report);
			(ours, theirs.join().expect("the scan thread does not panic"))
		});
		Ok((ours?, theirs?))
	}

	/// The outermost folder on the way to `path` that this listing has no
	/// files in, or `None` when every folder on the way holds something.
	///
	/// `path` is a key of another listing. This is how a folder that one
	/// side lacks entirely is told apart from single missing files.
	pub fn lacks_folder_of<'a>(&self, path: &'a str) -> Option<&'a str> {
		path
			.match_indices('/')
			.map(|(slash, _)| path.split_at(slash + 1).0)
			.find(|folder| !self.has_files_below(folder))
			.map(|folder| folder.trim_end_matches('/'))
	}

	/// True when some file's key starts with `folder`, which ends in `/`.
	/// Keys are sorted, so the first key at or after the folder decides.
	fn has_files_below(&self, folder: &str) -> bool {
		let onwards = (Bound::Included(folder), Bound::Unbounded);
		let mut from_folder = self.files.range::<str, _>(onwards);
		from_folder.next().is_some_and(|(key, _)| key.starts_with(folder))
	}

	/// The relative path as both listings spell it: NFC, `/` separated.
	fn key(relative: &Path) -> String {
		relative.to_string_lossy().nfc().collect()
	}
}

#[cfg(test)]
mod tests {
	use std::{
		fs,
		os::unix::fs::{PermissionsExt, symlink},
	};

	use super::*;
	use crate::engine::tests::{Pair, Recorder};

	impl Listing {
		fn paths(&self) -> Vec<&str> {
			self.files.keys().map(String::as_str).collect()
		}
	}

	#[test]
	fn lists_files_in_nested_folders_by_relative_path() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"12345");
		pair.in_source("2019/Urlaub/b.jpg", b"123");

		let listing = pair.scan().unwrap();

		assert_eq!(listing.paths(), ["2019/Urlaub/b.jpg", "a.jpg"]);
		assert_eq!(listing.files["a.jpg"].size, 5);
		assert_eq!(
			listing.files["2019/Urlaub/b.jpg"].path,
			Path::new("2019/Urlaub/b.jpg")
		);
	}

	#[test]
	fn records_the_modification_time() {
		let pair = Pair::new();
		let file = pair.in_source("a.jpg", b"1");

		let listing = pair.scan().unwrap();

		assert_eq!(
			listing.files["a.jpg"].modified,
			fs::metadata(file).unwrap().modified().unwrap()
		);
	}

	#[test]
	fn skips_system_files_and_everything_inside_system_folders() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");
		pair.in_source(".DS_Store", b"1");
		pair.in_source("2019/._b.jpg", b"1");
		pair.in_source("@eaDir/a.jpg/thumb.jpg", b"1");
		pair.in_source("c.jpg.filesync-partial", b"1");

		assert_eq!(pair.scan().unwrap().paths(), ["a.jpg"]);
	}

	#[test]
	fn skips_symlinks() {
		let pair = Pair::new();
		let real = pair.in_source("a.jpg", b"1");
		symlink(&real, pair.source.join("link.jpg")).unwrap();

		assert_eq!(pair.scan().unwrap().paths(), ["a.jpg"]);
	}

	#[test]
	fn empty_folders_do_not_appear() {
		let pair = Pair::new();
		fs::create_dir_all(pair.source.join("leer/tiefer")).unwrap();

		assert!(pair.scan().unwrap().files.is_empty());
	}

	#[test]
	fn keys_use_composed_unicode_whatever_the_disk_uses() {
		let pair = Pair::new();
		// "Müller" spelled with a separate combining diaeresis (NFD).
		pair.in_source("Mu\u{308}ller/a.jpg", b"1");

		let listing = pair.scan().unwrap();

		assert_eq!(listing.paths(), ["M\u{fc}ller/a.jpg"]);
		let on_disk = pair.source.join(&listing.files["M\u{fc}ller/a.jpg"].path);
		assert!(on_disk.is_file());
	}

	#[test]
	fn a_missing_root_is_reported_as_unavailable() {
		let pair = Pair::new();
		fs::remove_dir(&pair.source).unwrap();

		let error = pair.scan().unwrap_err();

		assert!(
			matches!(error, Error::FolderUnavailable { path } if path == pair.source)
		);
	}

	#[test]
	fn an_unreadable_subfolder_becomes_a_problem_and_the_scan_continues() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");
		pair.in_source("gesperrt/b.jpg", b"1");
		let locked = pair.source.join("gesperrt");
		fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

		let listing = pair.scan().unwrap();
		fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

		assert_eq!(listing.paths(), ["a.jpg"]);
		assert!(matches!(
			&listing.problems[..],
			[Error::Read { path, .. }] if *path == locked
		));
	}

	#[test]
	fn an_unreadable_root_is_an_error_not_an_empty_listing() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");
		fs::set_permissions(&pair.source, fs::Permissions::from_mode(0o000))
			.unwrap();

		let result = pair.scan();
		fs::set_permissions(&pair.source, fs::Permissions::from_mode(0o755))
			.unwrap();

		assert!(
			matches!(result, Err(Error::Read { path, .. }) if path == pair.source)
		);
	}

	#[test]
	fn stops_when_cancelled() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");

		let result = Listing::scan(
			&pair.source,
			Side::Source,
			&AtomicBool::new(true),
			&Recorder::ignore,
		);

		assert!(matches!(result, Err(Error::Cancelled)));
	}

	#[test]
	fn reports_each_folder_it_enters() {
		let pair = Pair::new();
		pair.in_target("a.jpg", b"1");
		pair.in_target("2019/b.jpg", b"1");
		let recorder = Recorder::default();

		Listing::scan(&pair.target, Side::Target, &AtomicBool::new(false), &|p| {
			recorder.record(p)
		})
		.unwrap();

		let folders: Vec<_> = recorder
			.events()
			.into_iter()
			.map(|event| match event {
				Progress::Scanning {
					side: Side::Target,
					folder,
					..
				} => folder,
				other => panic!("unexpected event {other:?}"),
			})
			.collect();
		assert_eq!(folders, ["", "2019"]);
	}

	#[test]
	fn names_the_outermost_folder_it_has_no_files_in() {
		let pair = Pair::new();
		pair.in_source("2019/a.jpg", b"1");
		pair.in_source("2019/Ostern/b.jpg", b"1");

		let listing = pair.scan().unwrap();

		assert_eq!(listing.lacks_folder_of("2020/Urlaub/x.jpg"), Some("2020"));
		assert_eq!(
			listing.lacks_folder_of("2019/Urlaub/Tag 1/x.jpg"),
			Some("2019/Urlaub")
		);
	}

	#[test]
	fn lacks_no_folder_when_every_one_on_the_way_holds_files() {
		let pair = Pair::new();
		pair.in_source("2019/Ostern/b.jpg", b"1");

		let listing = pair.scan().unwrap();

		assert_eq!(listing.lacks_folder_of("2019/Ostern/x.jpg"), None);
		assert_eq!(listing.lacks_folder_of("2019/x.jpg"), None);
		assert_eq!(listing.lacks_folder_of("x.jpg"), None);
	}

	#[test]
	fn a_folder_whose_name_merely_starts_the_same_is_still_lacking() {
		let pair = Pair::new();
		pair.in_source("Urlaub 2019/a.jpg", b"1");

		let listing = pair.scan().unwrap();

		assert_eq!(listing.lacks_folder_of("Urlaub/x.jpg"), Some("Urlaub"));
	}

	#[test]
	fn dates_two_seconds_apart_count_as_the_same() {
		let pair = Pair::new();
		Pair::set_modified(&pair.in_source("a.jpg", b"1"), 1_000);
		Pair::set_modified(&pair.in_source("b.jpg", b"1"), 1_002);
		Pair::set_modified(&pair.in_source("c.jpg", b"1"), 1_003);

		let files = pair.scan().unwrap().files;

		assert!(files["a.jpg"].same_date_as(&files["b.jpg"]));
		assert!(files["b.jpg"].same_date_as(&files["a.jpg"]));
		assert!(!files["a.jpg"].same_date_as(&files["c.jpg"]));
	}
}
