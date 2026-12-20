use std::{
	fs::File,
	io::{self, Read, Write},
	path::Path,
	time::Duration,
};

use serde::Deserialize;
use ureq::Agent;

use super::{Error, Version};

/// Where releases come from.
pub trait Server: Send + Sync {
	/// The latest version that can be installed from here, or `None` when
	/// there is none yet.
	fn latest(&self) -> Result<Option<Version>, Error>;

	/// Fetches the zipped app of a version into the file `to`.
	fn download(&self, version: Version, to: &Path) -> Result<(), Error>;
}

/// The app's repository on GitHub.
pub struct GitHub {
	/// `owner/name`.
	repository: &'static str,
}

impl GitHub {
	/// The name of the file a release has to offer: the zipped app.
	pub const ARCHIVE: &str = concat!(env!("CARGO_PKG_NAME"), ".zip");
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

	/// The repository named in Cargo.toml.
	pub fn of_this_app() -> Self {
		Self::at(env!("CARGO_PKG_REPOSITORY"))
			.expect("the repository in Cargo.toml is one on GitHub")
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

	/// Where the zipped app of a version is downloaded from: the release
	/// tagged with the version and a `v`. The address is built from the
	/// version alone, so nothing the server says ends up in it.
	fn archive_address(&self, version: Version) -> String {
		format!(
			"{}{}/releases/download/v{version}/{}",
			Self::SITE,
			self.repository,
			Self::ARCHIVE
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
			_ => Error::Unreachable,
		}
	}
}

impl Server for GitHub {
	fn latest(&self) -> Result<Option<Version>, Error> {
		let request = Self::agent(Self::ASKING)
			.get(self.latest_address())
			.header("Accept", "application/vnd.github+json");
		match request.call() {
			Ok(mut response) => {
				let described =
					response.body_mut().read_to_string().map_err(Self::failure)?;
				Described::version(&described)
			},
			// A repository without releases has no latest one.
			Err(ureq::Error::StatusCode(404)) => Ok(None),
			Err(error) => Err(Self::failure(error)),
		}
	}

	fn download(&self, version: Version, to: &Path) -> Result<(), Error> {
		let mut response = Self::agent(Self::DOWNLOADING)
			.get(self.archive_address(version))
			.call()
			.map_err(Self::failure)?;
		let mut incoming =
			response.body_mut().with_config().limit(Self::LARGEST_ARCHIVE).reader();
		let mut archive = File::create(to).map_err(Error::write)?;
		let mut chunk = vec![0; 64 * 1024];

		loop {
			let read = match incoming.read(&mut chunk) {
				Ok(0) => return Ok(()),
				Ok(read) => read,
				Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
				Err(_) => return Err(Error::Unreachable),
			};
			archive.write_all(&chunk[..read]).map_err(Error::write)?;
		}
	}
}

/// The parts of GitHub's description of a release that matter here.
#[derive(Deserialize)]
struct Described {
	tag_name: String,
	assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
	name: String,
}

impl Described {
	/// The version a description offers. `None` when it is not one the app
	/// can install: its tag is not a plain version, or the zipped app is
	/// not attached.
	fn version(json: &str) -> Result<Option<Version>, Error> {
		let described: Self =
			serde_json::from_str(json).map_err(|_| Error::BadResponse)?;
		let has_archive =
			described.assets.iter().any(|asset| asset.name == GitHub::ARCHIVE);
		Ok(Version::parse(&described.tag_name).filter(|_| has_archive))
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

	impl Described {
		/// What GitHub answers for a release with this tag and these files.
		fn json(tag: &str, assets: &[&str]) -> String {
			let assets: Vec<_> = assets
				.iter()
				.map(|name| format!(r#"{{"name": "{name}", "size": 4200000}}"#))
				.collect();
			format!(
				r#"{{"tag_name": "{tag}", "name": "{tag}", "draft": false,
				"assets": [{}], "body": "notes"}}"#,
				assets.join(",")
			)
		}
	}

	#[test]
	fn reads_the_version_from_the_tag() {
		let json = Described::json("v1.2.3", &["file_sync.zip"]);

		assert_eq!(Described::version(&json).unwrap(), Some(Version::of(1, 2, 3)));
	}

	#[test]
	fn a_release_without_the_zipped_app_cannot_be_installed() {
		let json = Described::json("v1.2.3", &["notes.txt", "file_sync.dmg"]);

		assert_eq!(Described::version(&json).unwrap(), None);
	}

	#[test]
	fn a_tag_that_is_not_a_plain_version_is_passed_over() {
		for tag in ["nightly", "v1.2.3-beta1", "1.2"] {
			let json = Described::json(tag, &["file_sync.zip"]);

			assert_eq!(Described::version(&json).unwrap(), None, "{tag}");
		}
	}

	#[test]
	fn an_answer_that_is_not_a_release_is_an_error() {
		for answer in ["", "<html>busy</html>", "{}", r#"{"message": "limit"}"#] {
			assert!(
				matches!(Described::version(answer), Err(Error::BadResponse)),
				"{answer}"
			);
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
			GitHub::example().archive_address(Version::of(1, 2, 3)),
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
		let ours = GitHub::of_this_app().latest();
		assert!(ours.is_ok(), "{ours:?}");

		// A repository that has releases, though none this app would take.
		let other =
			GitHub::at("https://github.com/dominikwilkowski/vault").unwrap();
		assert_eq!(other.latest().unwrap(), None);
	}

	#[test]
	fn this_app_has_a_repository_on_github() {
		assert_eq!(GitHub::of_this_app().repository, "dominikwilkowski/file_sync");
	}
}
