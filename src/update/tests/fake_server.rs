use std::{
	fs,
	path::{Path, PathBuf},
	sync::Mutex,
};

use crate::update::{Error, Release, Server};

/// A release server that answers what a test tells it to.
#[derive(Default)]
pub struct FakeServer {
	/// What `latest` answers; `None` for a repository without releases.
	pub latest: Option<String>,
	/// When set, the server cannot be reached at all.
	pub offline: bool,
	/// The archive handed out for any download.
	pub archive: Option<PathBuf>,
	/// Every release that was downloaded.
	pub downloads: Mutex<Vec<Release>>,
}

impl FakeServer {
	/// A server whose latest release has this tag and the app attached.
	pub fn offering(tag: &str) -> Self {
		Self {
			latest: Some(Release::json(tag, &[Release::ARCHIVE])),
			..Self::default()
		}
	}

	/// The same, handing out `archive` when the release is downloaded.
	pub fn serving(tag: &str, archive: PathBuf) -> Self {
		Self {
			archive: Some(archive),
			..Self::offering(tag)
		}
	}

	fn reach(&self) -> Result<(), Error> {
		match self.offline {
			true => Err(Error::Unreachable("no network in this test".into())),
			false => Ok(()),
		}
	}
}

impl Server for FakeServer {
	fn latest(&self) -> Result<Option<String>, Error> {
		self.reach()?;
		Ok(self.latest.clone())
	}

	fn download(&self, release: Release, to: &Path) -> Result<(), Error> {
		self.reach()?;
		self.downloads.lock().unwrap().push(release);
		let archive = self.archive.as_ref().ok_or(Error::BadResponse)?;
		fs::copy(archive, to).map_err(Error::write(to))?;
		Ok(())
	}
}
