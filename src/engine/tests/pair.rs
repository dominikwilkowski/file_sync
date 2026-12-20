use std::{
	fs::{self, File},
	path::{Path, PathBuf},
	time::{Duration, SystemTime},
};

use tempfile::{TempDir, tempdir};
use walkdir::WalkDir;

use crate::engine::{
	Diff, Error, Listing, Mode, Side, SyncReport, Watch, alias::Alias,
};

/// A source and a target folder next to each other in a temporary place.
pub struct Pair {
	keep: TempDir,
	pub source: PathBuf,
	pub target: PathBuf,
}

impl Pair {
	pub fn new() -> Self {
		let keep = tempdir().unwrap();
		let source = keep.path().join("source");
		let target = keep.path().join("target");
		fs::create_dir_all(&source).unwrap();
		fs::create_dir_all(&target).unwrap();
		Self {
			keep,
			source,
			target,
		}
	}

	/// A path next to the two folders, for things that are neither.
	pub fn beside(&self, name: &str) -> PathBuf {
		self.keep.path().join(name)
	}

	/// Writes a file with a fixed date, so that dates match across sides.
	pub fn in_source(&self, relative: &str, content: &[u8]) -> PathBuf {
		Self::write(&self.source, relative, content)
	}

	pub fn in_target(&self, relative: &str, content: &[u8]) -> PathBuf {
		Self::write(&self.target, relative, content)
	}

	pub fn in_both(&self, relative: &str, content: &[u8]) {
		self.in_source(relative, content);
		self.in_target(relative, content);
	}

	/// Makes a Finder alias in the source that points at `original`, dated
	/// like the files.
	pub fn alias_in_source(&self, relative: &str, original: &Path) -> PathBuf {
		let alias = self.source.join(relative);
		Alias::to(original).unwrap().write(&alias).unwrap();
		Self::set_modified(&alias, 1_000);
		alias
	}

	/// What the Finder alias at `file` points at. `None` says that it is an
	/// alias to nothing that is there; a file that is no alias fails.
	pub fn original(file: &Path) -> Option<PathBuf> {
		Alias::open(file).expect("a Finder alias").original
	}

	/// The path as the system spells it, which is how aliases report it.
	pub fn real(path: PathBuf) -> PathBuf {
		path.canonicalize().unwrap()
	}

	/// Lists the source folder.
	pub fn scan(&self) -> Result<Listing, Error> {
		Listing::scan(&self.source, Side::Source, Watch::idle())
	}

	pub fn compare(&self, mode: Mode) -> Diff {
		Diff::between(&self.source, &self.target, mode, Watch::idle()).unwrap()
	}

	/// Compares quickly and copies what differs.
	pub fn sync(&self) -> SyncReport {
		self.compare(Mode::Quick).sync(Watch::idle()).unwrap()
	}

	/// Writes `content` to `root/relative`, creating folders on the way,
	/// dated 1000 seconds after the Unix epoch.
	pub fn write(root: &Path, relative: &str, content: &[u8]) -> PathBuf {
		let path = root.join(relative);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(&path, content).unwrap();
		Self::set_modified(&path, 1_000);
		path
	}

	/// Sets the modification time to `seconds` after the Unix epoch.
	pub fn set_modified(path: &Path, seconds: u64) {
		let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
		File::options().write(true).open(path).unwrap().set_modified(time).unwrap();
	}

	/// Every file below `root`, relative and sorted, system files included.
	pub fn files(root: &Path) -> Vec<String> {
		let mut files: Vec<_> = WalkDir::new(root)
			.into_iter()
			.map(Result::unwrap)
			.filter(|entry| entry.file_type().is_file())
			.map(|entry| {
				let relative = entry.path().strip_prefix(root).unwrap();
				relative.to_string_lossy().into_owned()
			})
			.collect();
		files.sort();
		files
	}
}
