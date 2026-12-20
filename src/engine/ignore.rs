/// Files and folders that operating systems and NAS boxes create on their
/// own and that say nothing about the user's data.
///
/// Everything hidden counts: on a Mac a name starting with a dot is how the
/// system keeps its own bookkeeping (`.DS_Store`, `.Spotlight-V100`,
/// `.DocumentRevisions-V100`, `._` companions) out of sight.
pub struct SystemFiles;

impl SystemFiles {
	/// Suffix of a copy that is still being written. See `FileCopy`.
	pub const PARTIAL_SUFFIX: &str = ".filesync-partial";

	/// Lower-case names of housekeeping that is not hidden behind a dot.
	const NAMES: &[&str] = &[
		"thumbs.db",
		"desktop.ini",
		"$recycle.bin",
		"system volume information",
		"@eadir",
		"#recycle",
	];

	/// True when a file or folder of this name should be skipped.
	pub fn contains(name: &str) -> bool {
		let name = name.to_lowercase();
		name.starts_with('.')
			|| name.ends_with(Self::PARTIAL_SUFFIX)
			|| Self::NAMES.contains(&name.as_str())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn recognises_macos_housekeeping_files() {
		for name in [
			".DS_Store",
			"._IMG_0012.jpg",
			".Spotlight-V100",
			".Trashes",
			".fseventsd",
			".TemporaryItems",
			".apdisk",
		] {
			assert!(SystemFiles::contains(name), "{name}");
		}
	}

	#[test]
	fn recognises_windows_and_nas_housekeeping_files() {
		for name in [
			"Thumbs.db",
			"thumbs.db",
			"desktop.ini",
			"Desktop.ini",
			"$RECYCLE.BIN",
			"System Volume Information",
			"@eaDir",
			"#recycle",
		] {
			assert!(SystemFiles::contains(name), "{name}");
		}
	}

	#[test]
	fn recognises_its_own_unfinished_copies() {
		assert!(SystemFiles::contains("IMG_0012.jpg.filesync-partial"));
	}

	#[test]
	fn skips_everything_whose_name_starts_with_a_dot() {
		for name in [
			".DocumentRevisions-V100",
			".DocumentRevisions-V100-bad-1",
			".hidden-note.txt",
			".git",
		] {
			assert!(SystemFiles::contains(name), "{name}");
		}
	}

	#[test]
	fn keeps_ordinary_files() {
		for name in ["IMG_0012.jpg", "Urlaub 2019", "_scan.png", "Foto.v2.jpg"] {
			assert!(!SystemFiles::contains(name), "{name}");
		}
	}
}
