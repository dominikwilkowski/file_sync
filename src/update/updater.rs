use super::{Error, GitHub, Installation, Server, Version};

/// What the screen needs from an updater. It is a trait so that the screen
/// can be tested without a network or an installed app.
pub trait Updates: Send + Sync {
	/// The latest version, if it is newer than this copy of the app.
	fn check(&self) -> Result<Option<Version>, Error>;

	/// Whether this copy of the app can replace itself. A local build
	/// cannot; all it can do is point at the download page.
	fn can_install(&self) -> bool;

	/// Downloads a version and puts it in this app's place.
	fn install(&self, version: Version) -> Result<(), Error>;

	/// Starts the app again, from its place on disk.
	fn relaunch(&self) -> Result<(), Error>;
}

/// Updates this app from its releases.
pub struct Updater {
	server: Box<dyn Server>,
	current: Version,
	/// The app on disk and what a replacement has to satisfy, or why this
	/// copy cannot replace itself.
	installed: Result<(Installation, String), Error>,
}

impl Updater {
	/// The updater of the running app.
	pub fn for_this_app() -> Self {
		Self::new(
			Box::new(GitHub::of_this_app()),
			Version::current(),
			Installation::current(),
		)
	}

	/// An updater for the app at `installation`, which is `current`.
	/// Whatever an earlier update left behind is cleared away.
	pub fn new(
		server: Box<dyn Server>,
		current: Version,
		installation: Option<Installation>,
	) -> Self {
		let installed =
			installation.ok_or(Error::NotInstallable).and_then(|installation| {
				installation.clean_up();
				let publisher =
					installation.publisher()?.ok_or(Error::NotInstallable)?;
				Ok((installation, publisher))
			});
		Self {
			server,
			current,
			installed,
		}
	}

	/// Downloads `version`, checks it and puts it in the app's place.
	fn exchange(
		&self,
		installation: &Installation,
		publisher: &str,
		version: Version,
	) -> Result<(), Error> {
		let archive = installation.prepare_staging()?.join(GitHub::ARCHIVE);
		self.server.download(version, &archive)?;
		let candidate = installation.unpack(&archive)?;

		// The new app has to come from the publisher of this one, and be the
		// version that was announced rather than, say, an older one.
		let trusted = Installation::meets(&candidate, publisher)?
			&& Installation::version_of(&candidate) == Some(version);
		if !trusted {
			return Err(Error::Untrusted);
		}
		installation.replace_with(&candidate)
	}
}

impl Updates for Updater {
	fn check(&self) -> Result<Option<Version>, Error> {
		Ok(self.server.latest()?.filter(|latest| *latest > self.current))
	}

	fn can_install(&self) -> bool {
		// A copy that could not find out still offers to, so that what
		// stopped it is shown instead of swallowed.
		!matches!(self.installed, Err(Error::NotInstallable))
	}

	fn install(&self, version: Version) -> Result<(), Error> {
		let (installation, publisher) =
			self.installed.as_ref().map_err(Error::clone)?;
		let exchanged = self.exchange(installation, publisher, version);
		if exchanged.is_err() {
			installation.clean_up();
		}
		exchanged
	}

	fn relaunch(&self) -> Result<(), Error> {
		let (installation, _) = self.installed.as_ref().map_err(Error::clone)?;
		installation.relaunch()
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
			Self::new(Box::new(server), Version::of(1, 0, 0), None)
		}

		/// An updater for `app` as version 1.0.0 that accepts replacements
		/// meeting `requirement`, as if the app had a publisher.
		fn trusting(server: FakeServer, app: &Path, requirement: String) -> Self {
			Self {
				installed: Ok((Installation::at(app), requirement)),
				..Self::loose(server)
			}
		}
	}

	#[test]
	fn offers_a_release_that_is_newer() {
		let updater = Updater::loose(FakeServer::offering(Version::of(1, 2, 0)));

		assert_eq!(updater.check().unwrap(), Some(Version::of(1, 2, 0)));
	}

	#[test]
	fn offers_nothing_when_up_to_date_or_ahead() {
		for latest in [Version::of(1, 0, 0), Version::of(0, 9, 9)] {
			let updater = Updater::loose(FakeServer::offering(latest));

			assert_eq!(updater.check().unwrap(), None, "{latest}");
		}
	}

	#[test]
	fn offers_nothing_while_nothing_has_been_released() {
		let updater = Updater::loose(FakeServer::default());

		assert_eq!(updater.check().unwrap(), None);
	}

	#[test]
	fn an_unreachable_server_is_reported() {
		let server = FakeServer {
			offline: true,
			..FakeServer::default()
		};

		assert!(matches!(Updater::loose(server).check(), Err(Error::Unreachable)));
	}

	#[test]
	fn a_copy_that_is_not_installed_cannot_replace_itself() {
		let updater = Updater::loose(FakeServer::offering(Version::of(1, 1, 0)));

		assert!(!updater.can_install());
		assert!(matches!(
			updater.install(Version::of(1, 1, 0)),
			Err(Error::NotInstallable)
		));
	}

	#[test]
	fn a_copy_that_could_not_read_its_signature_says_so_when_installing() {
		let updater = Updater {
			installed: Err(Error::Tool { tool: "codesign" }),
			..Updater::loose(FakeServer::offering(Version::of(1, 1, 0)))
		};

		assert!(updater.can_install(), "the way to the error stays open");
		assert!(matches!(
			updater.install(Version::of(1, 1, 0)),
			Err(Error::Tool { tool: "codesign" })
		));
	}

	#[test]
	fn a_locally_signed_copy_cannot_replace_itself() {
		let app = FakeApp::build("1.0.0", "local");
		let updater = Updater::new(
			Box::new(FakeServer::offering(Version::of(1, 1, 0))),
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
			FakeServer::serving(Version::of(1, 1, 0), released.zipped()),
			&installed.bundle,
			Installation::own_requirement(&released.bundle),
		);

		assert!(updater.can_install());
		updater.install(Version::of(1, 1, 0)).unwrap();

		assert_eq!(FakeApp::mark_of(&installed.bundle), "new");
	}

	#[test]
	fn refuses_a_release_from_someone_else() {
		let installed = FakeApp::build("1.0.0", "old");
		let released = FakeApp::build("1.1.0", "impostor");
		let updater = Updater::trusting(
			FakeServer::serving(Version::of(1, 1, 0), released.zipped()),
			&installed.bundle,
			Installation::own_requirement(&installed.bundle),
		);

		let result = updater.install(Version::of(1, 1, 0));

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
			FakeServer::serving(Version::of(1, 1, 0), released.zipped()),
			&installed.bundle,
			Installation::own_requirement(&released.bundle),
		);

		let result = updater.install(Version::of(1, 1, 0));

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

		let result = updater.install(Version::of(1, 1, 0));

		assert!(matches!(result, Err(Error::Unreachable)));
		assert_eq!(FakeApp::mark_of(&installed.bundle), "old");
	}

	#[test]
	fn starting_clears_what_an_earlier_update_left_behind() {
		let installed = FakeApp::build("1.0.0", "current");
		let installation = Installation::at(&installed.bundle);
		installation.prepare_staging().unwrap();

		Updater::new(
			Box::new(FakeServer::default()),
			Version::of(1, 0, 0),
			Some(installation.clone()),
		);

		assert!(!installation.staging().exists());
	}
}
