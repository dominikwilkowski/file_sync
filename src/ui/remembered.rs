//! The two folders chosen last time, kept in a small file so the app opens
//! ready to go.

use std::{
	fs, io,
	path::{Path, PathBuf},
};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remembered {
	pub source: Option<PathBuf>,
	pub target: Option<PathBuf>,
	/// How many files each folder held at the last comparison. This is what
	/// lets the next comparison say how far along it is.
	pub source_files: Option<usize>,
	pub target_files: Option<usize>,
}

impl Remembered {
	const FILE_NAME: &str = "folders.json";

	/// Where the folders are kept: the app's own folder inside the place the
	/// operating system reserves for application configuration.
	pub fn config_file() -> Option<PathBuf> {
		let dirs = ProjectDirs::from("", "", env!("CARGO_PKG_NAME"))?;
		Some(dirs.config_dir().join(Self::FILE_NAME))
	}

	/// Reads the file. A missing or damaged file simply means nothing is
	/// remembered.
	pub fn load(file: &Path) -> Self {
		fs::read_to_string(file)
			.ok()
			.and_then(|json| serde_json::from_str(&json).ok())
			.unwrap_or_default()
	}

	pub fn save(&self, file: &Path) -> io::Result<()> {
		if let Some(folder) = file.parent() {
			fs::create_dir_all(folder)?;
		}
		fs::write(file, serde_json::to_string_pretty(self)?)
	}
}

#[cfg(test)]
mod tests {
	use tempfile::tempdir;

	use super::*;

	#[test]
	fn saved_folders_come_back_on_load() {
		let dir = tempdir().unwrap();
		let file = dir.path().join("folders.json");
		let remembered = Remembered {
			source: Some(PathBuf::from("/Users/eltern/Bilder/Fotos Müller")),
			target: Some(PathBuf::from("/Volumes/NAS/Fotos = Sicherung")),
			..Default::default()
		};

		remembered.save(&file).unwrap();

		assert_eq!(Remembered::load(&file), remembered);
	}

	#[test]
	fn saving_creates_the_folder_the_file_lives_in() {
		let dir = tempdir().unwrap();
		let file = dir.path().join("file_sync/folders.json");

		Remembered::default().save(&file).unwrap();

		assert!(file.is_file());
	}

	#[test]
	fn a_single_remembered_folder_leaves_the_other_empty() {
		let dir = tempdir().unwrap();
		let file = dir.path().join("folders.json");
		let remembered = Remembered {
			source: None,
			target: Some(PathBuf::from("/Volumes/NAS")),
			..Default::default()
		};

		remembered.save(&file).unwrap();

		assert_eq!(Remembered::load(&file), remembered);
	}

	#[test]
	fn file_counts_come_back_on_load() {
		let dir = tempdir().unwrap();
		let file = dir.path().join("folders.json");
		let remembered = Remembered {
			source: Some(PathBuf::from("/a")),
			target: Some(PathBuf::from("/b")),
			source_files: Some(537_464),
			target_files: Some(30_688),
		};

		remembered.save(&file).unwrap();

		assert_eq!(Remembered::load(&file), remembered);
	}

	#[test]
	fn a_missing_file_means_nothing_is_remembered() {
		let dir = tempdir().unwrap();

		assert_eq!(
			Remembered::load(&dir.path().join("nope.txt")),
			Remembered::default()
		);
	}

	#[test]
	fn a_damaged_file_means_nothing_is_remembered() {
		let dir = tempdir().unwrap();
		let file = dir.path().join("folders.json");
		fs::write(&file, [0xff, 0xfe, b'\n', b'x']).unwrap();

		assert_eq!(Remembered::load(&file), Remembered::default());
	}

	#[test]
	fn entries_the_app_does_not_know_are_ignored() {
		let dir = tempdir().unwrap();
		let file = dir.path().join("folders.json");
		fs::write(&file, r#"{"colour": "blue", "source": "/a"}"#).unwrap();

		assert_eq!(
			Remembered::load(&file),
			Remembered {
				source: Some(PathBuf::from("/a")),
				..Default::default()
			}
		);
	}

	#[test]
	fn the_config_file_is_named_after_the_app_not_translated() {
		let file = Remembered::config_file().unwrap();

		assert!(file.ends_with("file_sync/folders.json"), "{}", file.display());
	}
}
