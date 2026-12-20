use std::{
	fs,
	path::{Path, PathBuf},
	sync::Mutex,
};

use crate::update::{Error, Server, Version};

/// A release server that answers what a test tells it to.
#[derive(Default)]
pub struct FakeServer {
	/// What `latest` answers; `None` for a repository without releases.
	pub latest: Option<Version>,
	/// When set, the server cannot be reached at all.
	pub offline: bool,
	/// The archive handed out for any download.
	pub archive: Option<PathBuf>,
	/// Every version that was downloaded.
	pub downloads: Mutex<Vec<Version>>,
}

impl FakeServer {
	/// A server whose latest release is this version.
	pub fn offering(latest: Version) -> Self {
		Self {
			latest: Some(latest),
			..Self::default()
		}
	}

	/// The same, handing out `archive` when the release is downloaded.
	pub fn serving(latest: Version, archive: PathBuf) -> Self {
		Self {
			archive: Some(archive),
			..Self::offering(latest)
		}
	}

	fn reach(&self) -> Result<(), Error> {
		match self.offline {
			true => Err(Error::Unreachable),
			false => Ok(()),
		}
	}
}

impl Server for FakeServer {
	fn latest(&self) -> Result<Option<Version>, Error> {
		self.reach()?;
		Ok(self.latest)
	}

	fn download(&self, version: Version, to: &Path) -> Result<(), Error> {
		self.reach()?;
		self.downloads.lock().unwrap().push(version);
		let archive = self.archive.as_ref().ok_or(Error::BadResponse)?;
		fs::copy(archive, to).map_err(Error::write)?;
		Ok(())
	}
}
