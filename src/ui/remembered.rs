//! The two folders chosen last time, kept in a small text file so the app
//! opens ready to go.

use std::{
	fs, io,
	path::{Path, PathBuf},
};

use directories::ProjectDirs;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Remembered {
	pub source: Option<PathBuf>,
	pub target: Option<PathBuf>,
	/// How many files each folder held at the last comparison. This is what
	/// lets the next comparison say how far along it is.
	pub source_files: Option<usize>,
	pub target_files: Option<usize>,
}

impl Remembered {
	const FILE_NAME: &str = "folders.txt";
	const SOURCE: &str = "source";
	const TARGET: &str = "target";
	const SOURCE_FILES: &str = "source_files";
	const TARGET_FILES: &str = "target_files";

	/// Where the folders are kept: the app's own folder inside the place the
	/// operating system reserves for application configuration.
	pub fn config_file() -> Option<PathBuf> {
		let dirs = ProjectDirs::from("", "", env!("CARGO_PKG_NAME"))?;
		Some(dirs.config_dir().join(Self::FILE_NAME))
	}

	/// Reads the file. A missing or damaged file simply means nothing is
	/// remembered.
	pub fn load(file: &Path) -> Self {
		let mut remembered = Self::default();
		for line in fs::read_to_string(file).unwrap_or_default().lines() {
			match line.split_once('=') {
				Some((Self::SOURCE, path)) => remembered.source = Self::folder(path),
				Some((Self::TARGET, path)) => remembered.target = Self::folder(path),
				Some((Self::SOURCE_FILES, count)) => {
					remembered.source_files = count.parse().ok()
				},
				Some((Self::TARGET_FILES, count)) => {
					remembered.target_files = count.parse().ok()
				},
				_ => {},
			}
		}
		remembered
	}

	pub fn save(&self, file: &Path) -> io::Result<()> {
		if let Some(folder) = file.parent() {
			fs::create_dir_all(folder)?;
		}
		let path = |folder: &Option<PathBuf>| {
			folder.as_ref().map(|folder| folder.display().to_string())
		};
		let count = |files: Option<usize>| files.map(|files| files.to_string());
		let lines = [
			Self::line(Self::SOURCE, path(&self.source)),
			Self::line(Self::TARGET, path(&self.target)),
			Self::line(Self::SOURCE_FILES, count(self.source_files)),
			Self::line(Self::TARGET_FILES, count(self.target_files)),
		];
		fs::write(file, lines.concat())
	}

	/// One `key=value` line, or nothing for a value that is not known.
	fn line(key: &str, value: Option<String>) -> String {
		value.map(|value| format!("{key}={value}\n")).unwrap_or_default()
	}

	fn folder(path: &str) -> Option<PathBuf> {
		(!path.is_empty()).then(|| PathBuf::from(path))
	}
}

#[cfg(test)]
mod tests {
	use tempfile::tempdir;

	use super::*;

	#[test]
	fn saved_folders_come_back_on_load() {
		let dir = tempdir().unwrap();
		let file = dir.path().join("folders.txt");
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
		let file = dir.path().join("file_sync/folders.txt");

		Remembered::default().save(&file).unwrap();

		assert!(file.is_file());
	}

	#[test]
	fn a_single_remembered_folder_leaves_the_other_empty() {
		let dir = tempdir().unwrap();
		let file = dir.path().join("folders.txt");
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
		let file = dir.path().join("folders.txt");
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
	fn a_count_that_is_not_a_number_is_forgotten() {
		let dir = tempdir().unwrap();
		let file = dir.path().join("folders.txt");
		fs::write(&file, "source=/a\nsource_files=viele\n").unwrap();

		assert_eq!(Remembered::load(&file).source_files, None);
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
		let file = dir.path().join("folders.txt");
		fs::write(&file, [0xff, 0xfe, b'\n', b'x']).unwrap();

		assert_eq!(Remembered::load(&file), Remembered::default());
	}

	#[test]
	fn unknown_lines_are_ignored() {
		let dir = tempdir().unwrap();
		let file = dir.path().join("folders.txt");
		fs::write(&file, "colour=blue\nsource=/a\n\ntarget=\n").unwrap();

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

		assert!(file.ends_with("file_sync/folders.txt"), "{}", file.display());
	}
}
