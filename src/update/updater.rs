use super::{Error, GitHub, Installation, Release, Server, Version};

/// What the screen needs from an updater. It is a trait so that the screen
/// can be tested without a network or an installed app.
pub trait Updates: Send + Sync {
	/// The latest release, if it is newer than this copy of the app.
	fn check(&self) -> Result<Option<Release>, Error>;

	/// Whether this copy of the app can replace itself. A local build
	/// cannot; all it can do is point at the download page.
	fn can_install(&self) -> bool;

	/// Downloads a release and puts it in this app's place.
	fn install(&self, release: Release) -> Result<(), Error>;

	/// Starts the app again, from its place on disk.
	fn relaunch(&self) -> Result<(), Error>;

	/// The page a person downloads the latest release from.
	fn download_page(&self) -> String;
}

/// Updates this app from its releases.
pub struct Updater {
	server: Box<dyn Server>,
	download_page: String,
	current: Version,
	/// The app on disk and what a replacement has to satisfy; `None` when
	/// this copy cannot replace itself.
	installed: Option<(Installation, String)>,
}

impl Updater {
	/// The updater of the running app, if its repository is on GitHub.
	pub fn for_this_app() -> Option<Self> {
		let github = GitHub::of_this_app()?;
		let download_page = github.releases_page();
		Some(Self::new(
			Box::new(github),
			download_page,
			Version::current(),
			Installation::current(),
		))
	}

	/// An updater for the app at `installation`, which is `current`.
	/// Whatever an earlier update left behind is cleared away.
	pub fn new(
		server: Box<dyn Server>,
		download_page: String,
		current: Version,
		installation: Option<Installation>,
	) -> Self {
		let installed = installation.and_then(|installation| {
			installation.clean_up();
			let publisher = installation.publisher().ok().flatten()?;
			Some((installation, publisher))
		});
		Self {
			server,
			download_page,
			current,
			installed,
		}
	}

	/// Downloads `release`, checks it and puts it in the app's place.
	fn exchange(
		&self,
		installation: &Installation,
		publisher: &str,
		release: Release,
	) -> Result<(), Error> {
		let archive = installation.prepare_staging()?.join(Release::ARCHIVE);
		self.server.download(release, &archive)?;
		let candidate = installation.unpack(&archive)?;

		// The new app has to come from the publisher of this one, and be the
		// version that was announced rather than, say, an older one.
		let trusted = Installation::meets(&candidate, publisher)?
			&& Installation::version_of(&candidate) == Some(release.version);
		if !trusted {
			return Err(Error::Untrusted);
		}
		installation.replace_with(&candidate)
	}
}

impl Updates for Updater {
	fn check(&self) -> Result<Option<Release>, Error> {
		let Some(described) = self.server.latest()? else {
			return Ok(None);
		};
		let release = Release::from_json(&described)?;
		Ok(release.filter(|release| release.version > self.current))
	}

	fn can_install(&self) -> bool {
		self.installed.is_some()
	}

	fn install(&self, release: Release) -> Result<(), Error> {
		let (installation, publisher) =
			self.installed.as_ref().ok_or(Error::NotInstallable)?;
		let exchanged = self.exchange(installation, publisher, release);
		if exchanged.is_err() {
			installation.clean_up();
		}
		exchanged
	}

	fn relaunch(&self) -> Result<(), Error> {
		let (installation, _) =
			self.installed.as_ref().ok_or(Error::NotInstallable)?;
		installation.relaunch()
	}

	fn download_page(&self) -> String {
		self.download_page.clone()
	}
}

#[cfg(test)]
mod tests {
	use std::path::Path;

	use super::*;
	use crate::update::tests::{FakeApp, FakeServer};

	impl Updater {
		/// An updater of version 1.0.0 that is not installed anywhere.
		fn loose(server: FakeServer) -> Self {
			Self::new(
				Box::new(server),
				"https://example.com/releases".into(),
				Version::of(1, 0, 0),
				None,
			)
		}

		/// An updater for `app` as version 1.0.0 that accepts replacements
		/// meeting `requirement`, as if the app had a publisher.
		fn trusting(server: FakeServer, app: &Path, requirement: String) -> Self {
			Self {
				installed: Some((Installation::at(app), requirement)),
				..Self::loose(server)
			}
		}
	}

	#[test]
	fn offers_a_release_that_is_newer() {
		let updater = Updater::loose(FakeServer::offering("v1.2.0"));

		assert_eq!(updater.check().unwrap(), Some(Release::of(1, 2, 0)));
	}

	#[test]
	fn offers_nothing_when_up_to_date_or_ahead() {
		for tag in ["v1.0.0", "v0.9.9"] {
			let updater = Updater::loose(FakeServer::offering(tag));

			assert_eq!(updater.check().unwrap(), None, "{tag}");
		}
	}

	#[test]
	fn offers_nothing_while_nothing_has_been_released() {
		let updater = Updater::loose(FakeServer::default());

		assert_eq!(updater.check().unwrap(), None);
	}

	#[test]
	fn a_release_without_the_app_attached_is_not_offered() {
		let server = FakeServer {
			latest: Some(Release::json("v2.0.0", &["notes.txt"])),
			..FakeServer::default()
		};

		assert_eq!(Updater::loose(server).check().unwrap(), None);
	}

	#[test]
	fn an_unreachable_server_is_reported() {
		let server = FakeServer {
			offline: true,
			..FakeServer::default()
		};

		assert!(matches!(
			Updater::loose(server).check(),
			Err(Error::Unreachable(_))
		));
	}

	#[test]
	fn a_garbled_answer_is_reported() {
		let server = FakeServer {
			latest: Some("<html>".into()),
			..FakeServer::default()
		};

		assert!(matches!(Updater::loose(server).check(), Err(Error::BadResponse)));
	}

	#[test]
	fn knows_where_people_download_the_app() {
		let updater = Updater::loose(FakeServer::default());

		assert_eq!(updater.download_page(), "https://example.com/releases");
	}

	#[test]
	fn a_copy_that_is_not_installed_cannot_replace_itself() {
		let updater = Updater::loose(FakeServer::offering("v1.1.0"));

		assert!(!updater.can_install());
		assert!(matches!(
			updater.install(Release::of(1, 1, 0)),
			Err(Error::NotInstallable)
		));
	}

	#[test]
	fn a_locally_signed_copy_cannot_replace_itself() {
		let app = FakeApp::build("1.0.0", "local");
		let updater = Updater::new(
			Box::new(FakeServer::offering("v1.1.0")),
			String::new(),
			Version::of(1, 0, 0),
			Some(Installation::at(&app.bundle)),
		);

		assert!(!updater.can_install());
	}

	#[test]
	fn installs_a_release_from_the_same_publisher() {
		let installed = FakeApp::build("1.0.0", "old");
		let released = FakeApp::build("1.1.0", "new");
		let updater = Updater::trusting(
			FakeServer::serving("v1.1.0", released.zipped()),
			&installed.bundle,
			Installation::own_requirement(&released.bundle),
		);

		assert!(updater.can_install());
		updater.install(Release::of(1, 1, 0)).unwrap();

		assert_eq!(FakeApp::mark_of(&installed.bundle), "new");
	}

	#[test]
	fn refuses_a_release_from_someone_else() {
		let installed = FakeApp::build("1.0.0", "old");
		let released = FakeApp::build("1.1.0", "impostor");
		let updater = Updater::trusting(
			FakeServer::serving("v1.1.0", released.zipped()),
			&installed.bundle,
			Installation::own_requirement(&installed.bundle),
		);

		let result = updater.install(Release::of(1, 1, 0));

		assert!(matches!(result, Err(Error::Untrusted)));
		assert_eq!(FakeApp::mark_of(&installed.bundle), "old");
		assert!(
			!Installation::at(&installed.bundle).staging().exists(),
			"the refused download is thrown away"
		);
	}

	#[test]
	fn refuses_an_archive_holding_another_version_than_announced() {
		let installed = FakeApp::build("1.0.0", "old");
		let released = FakeApp::build("0.9.0", "older, validly signed");
		let updater = Updater::trusting(
			FakeServer::serving("v1.1.0", released.zipped()),
			&installed.bundle,
			Installation::own_requirement(&released.bundle),
		);

		let result = updater.install(Release::of(1, 1, 0));

		assert!(matches!(result, Err(Error::Untrusted)));
		assert_eq!(FakeApp::mark_of(&installed.bundle), "old");
	}

	#[test]
	fn a_failed_download_leaves_the_app_alone() {
		let installed = FakeApp::build("1.0.0", "old");
		let server = FakeServer {
			offline: true,
			..FakeServer::default()
		};
		let updater = Updater::trusting(
			server,
			&installed.bundle,
			Installation::own_requirement(&installed.bundle),
		);

		let result = updater.install(Release::of(1, 1, 0));

		assert!(matches!(result, Err(Error::Unreachable(_))));
		assert_eq!(FakeApp::mark_of(&installed.bundle), "old");
	}

	#[test]
	fn starting_clears_what_an_earlier_update_left_behind() {
		let installed = FakeApp::build("1.0.0", "current");
		let installation = Installation::at(&installed.bundle);
		installation.prepare_staging().unwrap();

		Updater::new(
			Box::new(FakeServer::default()),
			String::new(),
			Version::of(1, 0, 0),
			Some(installation.clone()),
		);

		assert!(!installation.staging().exists());
	}
}
