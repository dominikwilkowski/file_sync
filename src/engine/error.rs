use std::{
	io,
	path::{Path, PathBuf},
};

/// Everything that can go wrong in the engine.
///
/// The messages here are for logs and tests. Text for people is produced by
/// the UI, which translates each variant.
#[derive(Debug, thiserror::Error)]
pub enum Error {
	#[error("folder is not available: {}", path.display())]
	FolderUnavailable { path: PathBuf },

	#[error("source and target are the same folder")]
	SameFolder,

	#[error("one folder lies inside the other")]
	NestedFolders,

	#[error("cannot read {}", path.display())]
	Read {
		path: PathBuf,
		#[source]
		source: io::Error,
	},

	#[error("cannot write {}", path.display())]
	Write {
		path: PathBuf,
		#[source]
		source: io::Error,
	},

	#[error("cancelled")]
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
