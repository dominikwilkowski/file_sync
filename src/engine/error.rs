use std::{
	io,
	path::{Path, PathBuf},
};

/// Everything that can go wrong in the engine.
///
/// There is no text for people in here: the UI words each variant in the
/// user's language.
#[derive(Debug)]
pub enum Error {
	FolderUnavailable { path: PathBuf },
	SameFolder,
	NestedFolders,
	Read { path: PathBuf, source: io::Error },
	Write { path: PathBuf, source: io::Error },
	Cancelled,
}

impl Error {
	/// For `map_err`: an I/O error while reading `path`.
	pub(super) fn read(path: &Path) -> impl FnOnce(io::Error) -> Self {
		let path = path.to_owned();
		move |source| Self::Read { path, source }
	}

	/// A failure while walking the tree below `root`.
	pub(super) fn walk(root: &Path, error: walkdir::Error) -> Self {
		let path = error.path().unwrap_or(root).to_owned();
		Self::Read {
			path,
			source: error.into(),
		}
	}

	/// For `map_err`: an I/O error while writing `path`.
	pub(super) fn write(path: &Path) -> impl FnOnce(io::Error) -> Self {
		let path = path.to_owned();
		move |source| Self::Write { path, source }
	}
}
