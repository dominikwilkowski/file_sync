use std::{
	fs,
	path::{Path, PathBuf},
	process::Command,
};

use tempfile::{TempDir, tempdir};

use crate::update::Release;

/// A small but real app bundle named like this app, signed ad hoc, in a
/// folder of its own that stands in for `/Applications`.
pub struct FakeApp {
	keep: TempDir,
	pub bundle: PathBuf,
}

impl FakeApp {
	const NAME: &str = concat!(env!("CARGO_PKG_NAME"), ".app");

	/// Builds and signs an app of the given version. `mark` ends up inside
	/// the bundle, so that two apps can be told apart.
	pub fn build(version: &str, mark: &str) -> Self {
		let keep = tempdir().unwrap();
		let bundle = keep.path().join(Self::NAME);
		let contents = bundle.join("Contents");
		fs::create_dir_all(contents.join("MacOS")).unwrap();
		fs::create_dir_all(contents.join("Resources")).unwrap();
		fs::copy("/usr/bin/true", contents.join("MacOS/file_sync")).unwrap();
		fs::write(contents.join("Resources/mark.txt"), mark).unwrap();
		fs::write(
			contents.join("Info.plist"),
			format!(
				r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>test.file-sync</string>
<key>CFBundleExecutable</key><string>file_sync</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
</dict></plist>
"#
			),
		)
		.unwrap();
		let signed = Command::new("/usr/bin/codesign")
			.args(["--force", "--sign", "-"])
			.arg(&bundle)
			.output()
			.unwrap();
		assert!(signed.status.success(), "{signed:?}");
		Self { keep, bundle }
	}

	/// The folder the app lies in.
	pub fn folder(&self) -> &Path {
		self.keep.path()
	}

	/// What the app carries inside, to tell which one it is.
	pub fn mark_of(bundle: &Path) -> String {
		fs::read_to_string(bundle.join("Contents/Resources/mark.txt")).unwrap()
	}

	/// Zips the app the way a release does and returns the archive.
	pub fn zipped(&self) -> PathBuf {
		let archive = self.keep.path().join(Release::ARCHIVE);
		let zipped = Command::new("/usr/bin/ditto")
			.args(["-c", "-k", "--keepParent"])
			.arg(&self.bundle)
			.arg(&archive)
			.output()
			.unwrap();
		assert!(zipped.status.success(), "{zipped:?}");
		archive
	}
}
