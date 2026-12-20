use std::{
	fs::File,
	io::{self, Read, Write},
	path::Path,
	time::Duration,
};

use ureq::Agent;

use super::{Error, Release};

/// Where releases come from.
pub trait Server: Send + Sync {
	/// The server's description of the latest release, as it sends it, or
	/// `None` when nothing has been released yet.
	fn latest(&self) -> Result<Option<String>, Error>;

	/// Fetches the zipped app of a release into the file `to`.
	fn download(&self, release: Release, to: &Path) -> Result<(), Error>;
}

/// The app's repository on GitHub.
pub struct GitHub {
	/// `owner/name`.
	repository: &'static str,
}

impl GitHub {
	const SITE: &str = "https://github.com/";
	const API: &str = "https://api.github.com/";
	/// How the app introduces itself; GitHub's API insists on a name.
	const USER_AGENT: &str =
		concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));
	/// How long asking for the latest release may take.
	const ASKING: Duration = Duration::from_secs(30);
	/// How long downloading the app may take, slow connections included.
	const DOWNLOADING: Duration = Duration::from_secs(15 * 60);
	/// The most the app is willing to download as an update.
	const LARGEST_ARCHIVE: u64 = 300 * 1024 * 1024;

	/// The repository named in Cargo.toml, if it is on GitHub.
	pub fn of_this_app() -> Option<Self> {
		Self::at(env!("CARGO_PKG_REPOSITORY"))
	}

	/// The repository behind an address such as
	/// `https://github.com/owner/name`.
	pub fn at(address: &'static str) -> Option<Self> {
		let path = address.strip_prefix(Self::SITE)?;
		let path = path.strip_suffix('/').unwrap_or(path);
		let repository = path.strip_suffix(".git").unwrap_or(path);

		let (owner, name) = repository.split_once('/')?;
		let plain = |part: &str| {
			!part.is_empty()
				&& part.bytes().all(|byte| {
					byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')
				})
		};
		(plain(owner) && plain(name)).then_some(Self { repository })
	}

	/// The page a person downloads the latest release from.
	pub fn releases_page(&self) -> String {
		format!("{}{}/releases/latest", Self::SITE, self.repository)
	}

	/// Where GitHub describes the latest release.
	fn latest_address(&self) -> String {
		format!("{}repos/{}/releases/latest", Self::API, self.repository)
	}

	/// Where the zipped app of a release is downloaded from. The address is
	/// built from the version alone, so nothing the server says ends up in
	/// it.
	fn archive_address(&self, release: Release) -> String {
		format!(
			"{}{}/releases/download/{}/{}",
			Self::SITE,
			self.repository,
			release.tag(),
			Release::ARCHIVE
		)
	}

	/// A client that only speaks HTTPS and gives up after `patience`.
	fn agent(patience: Duration) -> Agent {
		Agent::config_builder()
			.https_only(true)
			.user_agent(Self::USER_AGENT)
			.timeout_global(Some(patience))
			.build()
			.into()
	}

	/// What a failed request means: the server said no, or it could not be
	/// reached.
	fn failure(error: ureq::Error) -> Error {
		match error {
			ureq::Error::StatusCode(_) => Error::BadResponse,
			other => Error::Unreachable(other.to_string()),
		}
	}
}

impl Server for GitHub {
	fn latest(&self) -> Result<Option<String>, Error> {
		let request = Self::agent(Self::ASKING)
			.get(self.latest_address())
			.header("Accept", "application/vnd.github+json");
		match request.call() {
			Ok(mut response) => {
				let described = response.body_mut().read_to_string();
				described.map(Some).map_err(Self::failure)
			},
			// A repository without releases has no latest one.
			Err(ureq::Error::StatusCode(404)) => Ok(None),
			Err(error) => Err(Self::failure(error)),
		}
	}

	fn download(&self, release: Release, to: &Path) -> Result<(), Error> {
		let mut response = Self::agent(Self::DOWNLOADING)
			.get(self.archive_address(release))
			.call()
			.map_err(Self::failure)?;
		let mut incoming =
			response.body_mut().with_config().limit(Self::LARGEST_ARCHIVE).reader();
		let mut archive = File::create(to).map_err(Error::write(to))?;
		let mut chunk = vec![0; 64 * 1024];

		loop {
			let read = match incoming.read(&mut chunk) {
				Ok(0) => return Ok(()),
				Ok(read) => read,
				Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
				Err(error) => return Err(Error::Unreachable(error.to_string())),
			};
			archive.write_all(&chunk[..read]).map_err(Error::write(to))?;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	impl GitHub {
		fn example() -> Self {
			Self::at("https://github.com/someone/some_app").unwrap()
		}
	}

	#[test]
	fn knows_the_repository_behind_an_address() {
		for address in [
			"https://github.com/someone/some_app",
			"https://github.com/someone/some_app/",
			"https://github.com/someone/some_app.git",
		] {
			assert_eq!(
				GitHub::at(address).unwrap().repository,
				"someone/some_app",
				"{address}"
			);
		}
	}

	#[test]
	fn anything_but_a_repository_on_github_is_refused() {
		for address in [
			"",
			"https://github.com/",
			"https://github.com/someone",
			"https://github.com/someone/some_app/releases",
			"https://example.com/someone/some_app",
			"http://github.com/someone/some_app",
			"https://github.com/some one/app",
		] {
			assert!(GitHub::at(address).is_none(), "{address}");
		}
	}

	#[test]
	fn asks_the_api_for_the_latest_release() {
		assert_eq!(
			GitHub::example().latest_address(),
			"https://api.github.com/repos/someone/some_app/releases/latest"
		);
	}

	#[test]
	fn downloads_the_archive_attached_to_the_tag() {
		assert_eq!(
			GitHub::example().archive_address(Release::of(1, 2, 3)),
			"https://github.com/someone/some_app/releases/download/v1.2.3/file_sync.zip"
		);
	}

	#[test]
	fn sends_people_to_the_latest_release_page() {
		assert_eq!(
			GitHub::example().releases_page(),
			"https://github.com/someone/some_app/releases/latest"
		);
	}

	#[test]
	#[ignore = "talks to GitHub; run by hand with `cargo test -- --ignored`"]
	fn the_real_server_answers() {
		let ours = GitHub::of_this_app().unwrap().latest();
		assert!(ours.is_ok(), "{ours:?}");

		// A repository that has releases, though none this app would take.
		let other =
			GitHub::at("https://github.com/dominikwilkowski/vault").unwrap();
		let described = other.latest().unwrap().unwrap();
		assert!(Release::from_json(&described).is_ok());
	}

	#[test]
	fn this_app_has_a_repository_on_github() {
		assert_eq!(
			GitHub::of_this_app().unwrap().repository,
			"dominikwilkowski/file_sync"
		);
	}
}
