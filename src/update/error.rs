use std::{
	io,
	path::{Path, PathBuf},
};

/// Everything that can go wrong while looking for or installing an update.
///
/// The messages here are for logs and tests. Text for people is produced by
/// the UI, which translates each variant.
#[derive(Debug, thiserror::Error)]
pub enum Error {
	#[error("cannot reach the release server: {0}")]
	Unreachable(String),

	#[error("the release server answered with something unexpected")]
	BadResponse,

	#[error("this copy of the app cannot replace itself")]
	NotInstallable,

	#[error("the update is not from the publisher of this app")]
	Untrusted,

	#[error("cannot write {}", path.display())]
	Write {
		path: PathBuf,
		#[source]
		source: io::Error,
	},

	#[error("the system tool {tool} failed")]
	Tool { tool: &'static str },
}

impl Error {
	/// For `map_err`: an I/O error while writing `path`.
	pub(super) fn write(path: &Path) -> impl FnOnce(io::Error) -> Self {
		let path = path.to_owned();
		move |source| Self::Write { path, source }
	}
}
