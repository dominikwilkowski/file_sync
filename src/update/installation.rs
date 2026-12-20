use std::{
	ffi::OsStr,
	fs, io,
	path::{Path, PathBuf},
	process::{Command, Output},
};

use super::{Error, Version};

/// A program that ships with macOS.
struct Tool {
	name: &'static str,
	path: &'static str,
}

impl Tool {
	const CODESIGN: Self = Self {
		name: "codesign",
		path: "/usr/bin/codesign",
	};
	const DITTO: Self = Self {
		name: "ditto",
		path: "/usr/bin/ditto",
	};
	const PLUTIL: Self = Self {
		name: "plutil",
		path: "/usr/bin/plutil",
	};
	const OPEN: Self = Self {
		name: "open",
		path: "/usr/bin/open",
	};

	/// Runs the tool and returns what it printed and how it ended. Only not
	/// being able to run it at all is an error here.
	fn run(&self, arguments: &[&OsStr]) -> Result<Output, Error> {
		Command::new(self.path)
			.args(arguments)
			.output()
			.map_err(|_| Error::Tool { tool: self.name })
	}

	/// Runs the tool and treats anything but success as an error.
	fn must(&self, arguments: &[&OsStr]) -> Result<Output, Error> {
		let output = self.run(arguments)?;
		match output.status.success() {
			true => Ok(output),
			false => Err(Error::Tool { tool: self.name }),
		}
	}
}

/// An app bundle on disk: the one this process runs from, which an update
/// replaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
	bundle: PathBuf,
}

impl Installation {
	/// Where an archive is unpacked, inside the staging folder.
	const UNPACKED: &str = "unpacked";
	/// Where the replaced app is kept, inside the staging folder.
	const REPLACED: &str = "replaced.app";

	/// The app bundle this process runs from, if it runs from one. A build
	/// started with `cargo run` does not.
	pub fn current() -> Option<Self> {
		Self::containing(&std::env::current_exe().ok()?)
	}

	/// The bundle an executable belongs to: `X.app/Contents/MacOS/x`.
	pub fn containing(executable: &Path) -> Option<Self> {
		let programs = executable.parent()?;
		let contents = programs.parent()?;
		let bundle = contents.parent()?;
		let is_bundle = programs.file_name()? == "MacOS"
			&& contents.file_name()? == "Contents"
			&& bundle.extension()? == "app";
		is_bundle.then(|| Self {
			bundle: bundle.to_owned(),
		})
	}

	pub fn bundle(&self) -> &Path {
		&self.bundle
	}

	/// What anything that replaces this app has to satisfy: being signed by
	/// the same publisher under the same identifier. `None` when the app is
	/// not signed by a publisher, as a local build is not.
	pub fn publisher(&self) -> Result<Option<String>, Error> {
		let described = Tool::CODESIGN.run(&[
			"-d".as_ref(),
			"-r-".as_ref(),
			self.bundle.as_ref(),
		])?;
		let text = String::from_utf8_lossy(&described.stdout);
		// A signature made without a certificate only pins the exact build,
		// which codesign marks with a leading `#`. Nothing but that very
		// build could ever replace it.
		let requirement = text
			.lines()
			.filter(|line| !line.starts_with('#'))
			.find_map(|line| line.split_once("designated => "))
			.map(|(_, requirement)| requirement.trim().to_owned());
		Ok(requirement.filter(|requirement| requirement.contains("anchor apple")))
	}

	/// True when the app at `candidate` carries a valid signature that
	/// satisfies `requirement`.
	pub fn meets(candidate: &Path, requirement: &str) -> Result<bool, Error> {
		let requirement = format!("-R={requirement}");
		let verified = Tool::CODESIGN.run(&[
			"--verify".as_ref(),
			"--deep".as_ref(),
			"--strict".as_ref(),
			requirement.as_ref(),
			candidate.as_ref(),
		])?;
		Ok(verified.status.success())
	}

	/// The version an app bundle says it is.
	pub fn version_of(app: &Path) -> Option<Version> {
		let info = app.join("Contents/Info.plist");
		let read = Tool::PLUTIL
			.must(&[
				"-extract".as_ref(),
				"CFBundleShortVersionString".as_ref(),
				"raw".as_ref(),
				"-o".as_ref(),
				"-".as_ref(),
				info.as_ref(),
			])
			.ok()?;
		Version::parse(String::from_utf8_lossy(&read.stdout).trim())
	}

	/// The hidden folder next to the app in which an update is prepared.
	/// Being on the same drive, the new app can be moved into place in one
	/// step.
	pub fn staging(&self) -> PathBuf {
		let name = self.bundle.file_stem().unwrap_or_default().to_string_lossy();
		self.bundle.with_file_name(format!(".{name}-update"))
	}

	/// Empties the staging folder, creating it if need be.
	pub fn prepare_staging(&self) -> Result<PathBuf, Error> {
		let staging = self.staging();
		match fs::remove_dir_all(&staging) {
			Err(error) if error.kind() != io::ErrorKind::NotFound => {
				return Err(Error::write(&staging)(error));
			},
			_ => {},
		}
		fs::create_dir_all(&staging).map_err(Error::write(&staging))?;
		Ok(staging)
	}

	/// Removes the staging folder and with it the app an update replaced.
	pub fn clean_up(&self) {
		// Best effort: whatever stays is removed before the next update.
		let _ = fs::remove_dir_all(self.staging());
	}

	/// Unpacks a release archive in the staging folder and returns the app
	/// that was in it.
	pub fn unpack(&self, archive: &Path) -> Result<PathBuf, Error> {
		let unpacked = self.staging().join(Self::UNPACKED);
		Tool::DITTO.must(&[
			"-x".as_ref(),
			"-k".as_ref(),
			archive.as_ref(),
			unpacked.as_ref(),
		])?;
		let app = unpacked.join(self.bundle.file_name().unwrap_or_default());
		match app.is_dir() {
			true => Ok(app),
			false => Err(Error::BadResponse),
		}
	}

	/// Puts `candidate` in this app's place. The app it replaces is kept in
	/// the staging folder, so the running process loses nothing; if the
	/// exchange fails half way, the old app is put back.
	pub fn replace_with(&self, candidate: &Path) -> Result<(), Error> {
		let replaced = self.staging().join(Self::REPLACED);
		fs::rename(&self.bundle, &replaced).map_err(Error::write(&self.bundle))?;
		fs::rename(candidate, &self.bundle).map_err(|source| {
			let _ = fs::rename(&replaced, &self.bundle);
			Error::write(&self.bundle)(source)
		})
	}

	/// Starts the app at this place as a new process.
	pub fn relaunch(&self) -> Result<(), Error> {
		Tool::OPEN.must(&["-n".as_ref(), self.bundle.as_ref()])?;
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::update::tests::FakeApp;

	impl Installation {
		pub(crate) fn at(bundle: &Path) -> Self {
			Self {
				bundle: bundle.to_owned(),
			}
		}

		/// The requirement an app states for itself, whoever signed it.
		pub(crate) fn own_requirement(app: &Path) -> String {
			let described = std::process::Command::new("/usr/bin/codesign")
				.args(["-d", "-r-"])
				.arg(app)
				.output()
				.unwrap();
			let text = String::from_utf8(described.stdout).unwrap();
			text.trim().split_once("designated => ").unwrap().1.to_owned()
		}
	}

	#[test]
	fn finds_the_bundle_an_executable_belongs_to() {
		let executable =
			Path::new("/Applications/file_sync.app/Contents/MacOS/file_sync");

		assert_eq!(
			Installation::containing(executable).unwrap().bundle(),
			Path::new("/Applications/file_sync.app")
		);
	}

	#[test]
	fn an_executable_outside_a_bundle_has_no_installation() {
		for executable in [
			"/Users/me/Sites/file_sync/target/debug/file_sync",
			"/Applications/file_sync/Contents/MacOS/file_sync",
			"/Applications/file_sync.app/Contents/Resources/file_sync",
			"/file_sync",
		] {
			assert_eq!(Installation::containing(Path::new(executable)), None);
		}
	}

	#[test]
	fn prepares_updates_in_a_hidden_folder_next_to_the_app() {
		let installation =
			Installation::at(Path::new("/Applications/file_sync.app"));

		assert_eq!(
			installation.staging(),
			Path::new("/Applications/.file_sync-update")
		);
	}

	#[test]
	fn a_prepared_staging_folder_is_empty() {
		let app = FakeApp::build("1.0.0", "old");
		let installation = Installation::at(&app.bundle);
		fs::create_dir_all(installation.staging().join("leftover")).unwrap();

		let staging = installation.prepare_staging().unwrap();

		assert_eq!(staging, installation.staging());
		assert_eq!(fs::read_dir(staging).unwrap().count(), 0);
	}

	#[test]
	fn a_system_app_is_signed_by_a_publisher() {
		let calculator =
			Installation::at(Path::new("/System/Applications/Calculator.app"));

		let publisher = calculator.publisher().unwrap().unwrap();

		assert!(publisher.contains("anchor apple"), "{publisher}");
		assert!(publisher.contains("com.apple.calculator"), "{publisher}");
	}

	#[test]
	fn a_locally_signed_app_has_no_publisher() {
		let app = FakeApp::build("1.0.0", "local");

		assert_eq!(Installation::at(&app.bundle).publisher().unwrap(), None);
	}

	#[test]
	fn an_app_meets_the_requirement_of_its_own_signature() {
		let app = FakeApp::build("1.0.0", "one");
		let requirement = Installation::own_requirement(&app.bundle);

		assert!(Installation::meets(&app.bundle, &requirement).unwrap());
	}

	#[test]
	fn an_app_signed_differently_does_not_meet_it() {
		let ours = FakeApp::build("1.0.0", "ours");
		let theirs = FakeApp::build("1.0.0", "theirs");
		let requirement = Installation::own_requirement(&ours.bundle);

		assert!(!Installation::meets(&theirs.bundle, &requirement).unwrap());
		assert!(!Installation::meets(&theirs.bundle, "anchor apple").unwrap());
	}

	#[test]
	fn an_app_changed_after_signing_meets_nothing() {
		let app = FakeApp::build("1.0.0", "original");
		let requirement = Installation::own_requirement(&app.bundle);
		fs::write(app.bundle.join("Contents/Resources/mark.txt"), "tampered")
			.unwrap();

		assert!(!Installation::meets(&app.bundle, &requirement).unwrap());
	}

	#[test]
	fn reads_the_version_an_app_says_it_is() {
		let app = FakeApp::build("1.4.2", "any");

		assert_eq!(
			Installation::version_of(&app.bundle),
			Some(Version::of(1, 4, 2))
		);
		assert_eq!(Installation::version_of(app.folder()), None);
	}

	#[test]
	fn unpacks_the_app_from_a_release_archive() {
		let installed = FakeApp::build("1.0.0", "old");
		let released = FakeApp::build("1.1.0", "new");
		let installation = Installation::at(&installed.bundle);
		installation.prepare_staging().unwrap();

		let unpacked = installation.unpack(&released.zipped()).unwrap();

		assert!(unpacked.starts_with(installation.staging()));
		assert_eq!(FakeApp::mark_of(&unpacked), "new");
		let requirement = Installation::own_requirement(&released.bundle);
		assert!(
			Installation::meets(&unpacked, &requirement).unwrap(),
			"the signature survives packing and unpacking"
		);
	}

	#[test]
	fn an_archive_without_the_app_is_refused() {
		let installed = FakeApp::build("1.0.0", "old");
		let installation = Installation::at(&installed.bundle);
		installation.prepare_staging().unwrap();
		let not_an_archive = installed.folder().join("file_sync.zip");
		fs::write(&not_an_archive, "this is not a zip file").unwrap();

		assert!(installation.unpack(&not_an_archive).is_err());
	}

	#[test]
	fn replacing_swaps_the_app_and_keeps_the_old_one_aside() {
		let installed = FakeApp::build("1.0.0", "old");
		let released = FakeApp::build("1.1.0", "new");
		let installation = Installation::at(&installed.bundle);
		installation.prepare_staging().unwrap();
		let unpacked = installation.unpack(&released.zipped()).unwrap();

		installation.replace_with(&unpacked).unwrap();

		assert_eq!(FakeApp::mark_of(&installed.bundle), "new");
		let kept: Vec<_> = fs::read_dir(installation.staging())
			.unwrap()
			.map(|entry| entry.unwrap().path())
			.filter(|path| path.join("Contents/Resources/mark.txt").is_file())
			.map(|path| FakeApp::mark_of(&path))
			.collect();
		assert_eq!(kept, ["old"], "the running copy stays intact");
	}

	#[test]
	fn a_failed_replacement_leaves_the_app_in_place() {
		let installed = FakeApp::build("1.0.0", "old");
		let installation = Installation::at(&installed.bundle);
		let staging = installation.prepare_staging().unwrap();

		let result = installation.replace_with(&staging.join("missing.app"));

		assert!(matches!(result, Err(Error::Write { .. })));
		assert_eq!(FakeApp::mark_of(&installed.bundle), "old");
	}

	#[test]
	fn cleaning_up_removes_what_an_update_left_behind() {
		let installed = FakeApp::build("1.0.0", "old");
		let installation = Installation::at(&installed.bundle);
		installation.prepare_staging().unwrap();

		installation.clean_up();

		assert!(!installation.staging().exists());
		assert!(installed.bundle.exists());
	}
}
