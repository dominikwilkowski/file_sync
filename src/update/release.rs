use serde::Deserialize;

use super::{Error, Version};

/// A version of the app that is published and can be installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Release {
	pub version: Version,
}

impl Release {
	/// The name of the file a release has to offer: the zipped app.
	pub const ARCHIVE: &str = concat!(env!("CARGO_PKG_NAME"), ".zip");

	/// Reads GitHub's description of a release. `None` when it is not one
	/// the app can install: its tag is not a plain version, or the zipped
	/// app is not attached.
	pub fn from_json(json: &str) -> Result<Option<Self>, Error> {
		let described: Described =
			serde_json::from_str(json).map_err(|_| Error::BadResponse)?;
		let has_archive =
			described.assets.iter().any(|asset| asset.name == Self::ARCHIVE);
		let version = Version::parse(&described.tag_name);
		Ok(version.filter(|_| has_archive).map(|version| Self { version }))
	}

	/// The tag this release carries in the repository.
	pub fn tag(&self) -> String {
		format!("v{}", self.version)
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

#[cfg(test)]
mod tests {
	use super::*;

	impl Release {
		pub(crate) fn of(major: u64, minor: u64, patch: u64) -> Self {
			Self {
				version: Version::of(major, minor, patch),
			}
		}

		/// What GitHub answers for a release with this tag and these files.
		pub(crate) fn json(tag: &str, assets: &[&str]) -> String {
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
		let json = Release::json("v1.2.3", &["file_sync.zip"]);

		assert_eq!(Release::from_json(&json).unwrap(), Some(Release::of(1, 2, 3)));
	}

	#[test]
	fn a_release_without_the_zipped_app_cannot_be_installed() {
		let json = Release::json("v1.2.3", &["notes.txt", "file_sync.dmg"]);

		assert_eq!(Release::from_json(&json).unwrap(), None);
	}

	#[test]
	fn a_tag_that_is_not_a_plain_version_is_passed_over() {
		for tag in ["nightly", "v1.2.3-beta1", "1.2"] {
			let json = Release::json(tag, &["file_sync.zip"]);

			assert_eq!(Release::from_json(&json).unwrap(), None, "{tag}");
		}
	}

	#[test]
	fn an_answer_that_is_not_a_release_is_an_error() {
		for answer in ["", "<html>busy</html>", "{}", r#"{"message": "limit"}"#] {
			assert!(
				matches!(Release::from_json(answer), Err(Error::BadResponse)),
				"{answer}"
			);
		}
	}

	#[test]
	fn the_tag_is_the_version_with_a_v() {
		assert_eq!(Release::of(1, 2, 3).tag(), "v1.2.3");
	}

	#[test]
	fn the_archive_is_named_after_the_app() {
		assert_eq!(Release::ARCHIVE, "file_sync.zip");
	}
}
