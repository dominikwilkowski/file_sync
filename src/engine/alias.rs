//! Finder aliases: small files that point at another file or folder.
//!
//! An alias is more than its bytes. Finder treats the file as an alias only
//! while a flag beside its contents says so, and the contents name one place
//! on one drive. Copied like a photo, the flag is lost and a blank document
//! arrives. Copied with the flag, it still points back into the source. So
//! an alias is written anew in the target, and where it pointed into the
//! source folder it points at the same place in the target folder instead.

use std::{
	fs::{self, File},
	io::{self, Read},
	path::{Path, PathBuf},
};

use objc2::rc::Retained;
use objc2_foundation::{
	NSData, NSURL, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions,
};

pub(super) struct Alias {
	/// Where it points, in the form macOS keeps in the file.
	bookmark: Retained<NSData>,
	/// The file or folder it points at, if that can be found right now.
	pub original: Option<PathBuf>,
}

impl Alias {
	/// What the contents of every alias begin with.
	const MARK: &[u8] = b"book\0\0\0\0mark\0\0\0\0";

	/// Reads the alias at `file`, or `None` when the file is something
	/// else. `start` is the beginning of the file's contents, which rules
	/// out nearly every other file without asking the system.
	pub fn read(file: &Path, start: &[u8]) -> Option<Self> {
		if !start.starts_with(Self::MARK) {
			return None;
		}
		let url = NSURL::from_file_path(file)?;
		// Looking must never put a question on screen or connect a drive.
		let quietly = NSURLBookmarkResolutionOptions::WithoutUI
			| NSURLBookmarkResolutionOptions::WithoutMounting;
		let original =
			match NSURL::URLByResolvingAliasFileAtURL_options_error(&url, quietly) {
				// A file without the flag comes back as itself.
				Ok(itself) if itself == url => return None,
				Ok(original) => {
					original.to_file_path().and_then(|path| path.canonicalize().ok())
				},
				// What it points at is gone, or its drive is not connected.
				Err(_) => None,
			};
		let bookmark = NSURL::bookmarkDataWithContentsOfURL_error(&url).ok()?;
		Some(Self { bookmark, original })
	}

	/// Reads the alias at `file` when nothing of the file is at hand yet.
	pub fn open(file: &Path) -> Option<Self> {
		let mut start = [0; Self::MARK.len()];
		File::open(file).and_then(|mut file| file.read_exact(&mut start)).ok()?;
		Self::read(file, &start)
	}

	/// An alias that points at `original`, which has to exist.
	pub fn to(original: &Path) -> Option<Self> {
		let bookmark = NSURL::from_file_path(original)?
			.bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
				NSURLBookmarkCreationOptions::SuitableForBookmarkFile,
				None,
				None,
			)
			.ok()?;
		Some(Self {
			bookmark,
			original: original.canonicalize().ok(),
		})
	}

	/// Where a copy of this alias in `target` should point. Something
	/// inside `source` has its counterpart in `target`; if that is not there,
	/// or the alias points elsewhere, the original itself. `None` when the
	/// alias points at nothing that can be found.
	fn destination(&self, source: &Path, target: &Path) -> Option<PathBuf> {
		let original = self.original.as_deref()?;
		let counterpart = source
			.canonicalize()
			.ok()
			.and_then(|source| original.strip_prefix(source).ok())
			.zip(target.canonicalize().ok())
			.map(|(inside, target)| target.join(inside))
			.filter(|counterpart| counterpart.exists());
		Some(counterpart.unwrap_or_else(|| original.to_owned()))
	}

	/// The alias to write into `target` for this one found in `source`. An
	/// alias that cannot be pointed anywhere better stays as it is.
	pub fn moved(self, source: &Path, target: &Path) -> Self {
		self
			.destination(source, target)
			.and_then(|destination| Self::to(&destination))
			.unwrap_or(self)
	}

	/// True when both files are aliases and `theirs` in `target` is what a
	/// copy of `ours` from `source` would be, whatever their bytes say.
	pub fn correspond(
		ours: &Path,
		theirs: &Path,
		source: &Path,
		target: &Path,
	) -> bool {
		let (Some(ours), Some(theirs)) = (Self::open(ours), Self::open(theirs))
		else {
			return false;
		};
		match ours.destination(source, target) {
			Some(destination) => theirs.original == Some(destination),
			// Pointing at nothing, it was copied as it is.
			None => ours.bookmark == theirs.bookmark,
		}
	}

	/// True when `ours` is an alias and `theirs` has only the bytes of one,
	/// which is what a plain copy leaves behind. `start` is how both begin.
	pub fn stripped(ours: &Path, theirs: &Path, start: &[u8]) -> bool {
		Self::read(ours, start).is_some() && Self::read(theirs, start).is_none()
	}

	/// Writes the alias to `file`, flag included, and returns its size.
	pub fn write(&self, file: &Path) -> io::Result<u64> {
		let url = NSURL::from_file_path(file)
			.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
		NSURL::writeBookmarkData_toURL_options_error(&self.bookmark, &url, 0)
			.map_err(|error| {
				io::Error::other(error.localizedDescription().to_string())
			})?;
		Ok(fs::metadata(file)?.len())
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::engine::tests::Pair;

	#[test]
	fn an_alias_knows_what_it_points_at() {
		let pair = Pair::new();
		let original = pair.in_source("Arbeiten/a.jpg", b"1");
		let alias = pair.beside("alias");
		Alias::to(&original).unwrap().write(&alias).unwrap();

		let read = Alias::open(&alias).expect("an alias");

		assert_eq!(read.original, Some(original.canonicalize().unwrap()));
	}

	#[test]
	fn an_alias_to_something_that_is_gone_is_still_an_alias() {
		let pair = Pair::new();
		let original = pair.in_source("a.jpg", b"1");
		let alias = pair.beside("alias");
		Alias::to(&original).unwrap().write(&alias).unwrap();
		fs::remove_file(original).unwrap();

		let read = Alias::open(&alias).expect("an alias");

		assert_eq!(read.original, None);
	}

	#[test]
	fn an_ordinary_file_is_no_alias() {
		let pair = Pair::new();
		let photo = pair.in_source("a.jpg", b"some photo, longer than the mark");

		assert!(Alias::open(&photo).is_none());
	}

	#[test]
	fn the_bytes_of_an_alias_without_the_flag_are_no_alias() {
		let pair = Pair::new();
		let original = pair.in_source("a.jpg", b"1");
		let alias = pair.beside("alias");
		Alias::to(&original).unwrap().write(&alias).unwrap();
		let bytes_only = pair.in_source("copied", &fs::read(&alias).unwrap());

		assert!(Alias::open(&bytes_only).is_none());
	}

	#[test]
	fn writing_replaces_what_an_earlier_attempt_left_behind() {
		let pair = Pair::new();
		let original = pair.in_source("a.jpg", b"1");
		let leftover = pair.in_source("alias", b"half of an older attempt");

		Alias::to(&original).unwrap().write(&leftover).unwrap();

		assert!(Alias::open(&leftover).is_some());
	}
}
