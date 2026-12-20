use std::{
	fs::{self, File},
	io::{self, Read, Write},
	path::{Path, PathBuf},
	sync::atomic::{AtomicBool, Ordering},
};

use super::{CHUNK_SIZE, Diff, Error, Progress, Report, SystemFiles};

/// What a sync did.
#[derive(Debug, Default)]
pub struct SyncReport {
	pub copied: usize,
	pub bytes: u64,
	/// Files that could not be copied. The rest of the run carried on.
	pub failed: Vec<Error>,
}

impl Diff {
	/// Copies every missing or different file from the source into the
	/// target.
	///
	/// Reads only from the source and never deletes anything in the target.
	pub fn sync(
		&self,
		cancel: &AtomicBool,
		report: Report,
	) -> Result<SyncReport, Error> {
		let total = self.to_copy().count();
		let bytes_total = self.bytes_to_copy();
		let mut outcome = SyncReport::default();
		let mut bytes_before = 0;

		for (done, entry) in self.to_copy().enumerate() {
			// A drive that went away must stop the run, and must never be
			// replaced by a freshly created local folder of the same name.
			for root in [&self.source, &self.target] {
				if !root.is_dir() {
					return Err(Error::FolderUnavailable { path: root.clone() });
				}
			}

			let progress = |done, bytes_done| Progress::Copying {
				done,
				total,
				bytes_done,
				bytes_total,
				folder: entry.folder().to_owned(),
			};
			report(progress(done, bytes_before));

			let copy = FileCopy {
				from: &entry.source_file,
				to: &entry.target_file,
			};
			let mut bytes_written = 0;
			let copied = copy.run(cancel, &mut |bytes| {
				bytes_written += bytes;
				report(progress(done, bytes_before + bytes_written));
			});
			bytes_before += entry.size;
			report(progress(done + 1, bytes_before));

			match copied {
				Ok(bytes) => {
					outcome.copied += 1;
					outcome.bytes += bytes;
				},
				Err(Error::Cancelled) => return Err(Error::Cancelled),
				Err(failure) => outcome.failed.push(failure),
			}
		}
		Ok(outcome)
	}
}

/// One file on its way from the source to the target.
///
/// The file is written under a temporary name next to its destination and
/// renamed once it is complete, so an interrupted copy leaves no half-written
/// file under a real name and never destroys the file it was about to replace.
struct FileCopy<'a> {
	from: &'a Path,
	to: &'a Path,
}

impl FileCopy<'_> {
	/// Copies the file and returns the number of bytes written.
	fn run(
		&self,
		cancel: &AtomicBool,
		on_progress: &mut dyn FnMut(u64),
	) -> Result<u64, Error> {
		let partial = self.partial();
		let copied = self.write(&partial, cancel, on_progress).and_then(|bytes| {
			fs::rename(&partial, self.to)
				.map(|()| bytes)
				.map_err(Error::write(self.to))
		});
		if copied.is_err() {
			// Best effort: scans skip a leftover and the next run overwrites it.
			let _ = fs::remove_file(&partial);
		}
		copied
	}

	/// The temporary neighbour of the destination.
	fn partial(&self) -> PathBuf {
		let mut name = self.to.file_name().unwrap_or_default().to_owned();
		name.push(SystemFiles::PARTIAL_SUFFIX);
		self.to.with_file_name(name)
	}

	/// Writes the source's bytes and modification date to `partial`.
	/// Failures name the real destination, which is what the user knows.
	fn write(
		&self,
		partial: &Path,
		cancel: &AtomicBool,
		on_progress: &mut dyn FnMut(u64),
	) -> Result<u64, Error> {
		// Open the source first so that an unreadable file creates no folders.
		let mut source = File::open(self.from).map_err(Error::read(self.from))?;
		let modified = source
			.metadata()
			.and_then(|metadata| metadata.modified())
			.map_err(Error::read(self.from))?;

		if let Some(folder) = partial.parent() {
			fs::create_dir_all(folder).map_err(Error::write(self.to))?;
		}
		let mut target = File::create(partial).map_err(Error::write(self.to))?;
		let mut chunk = vec![0; CHUNK_SIZE];
		let mut bytes = 0;

		loop {
			if cancel.load(Ordering::Relaxed) {
				return Err(Error::Cancelled);
			}
			let read = match source.read(&mut chunk) {
				Ok(0) => break,
				Ok(read) => read,
				Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
				Err(error) => return Err(Error::read(self.from)(error)),
			};
			target.write_all(&chunk[..read]).map_err(Error::write(self.to))?;
			bytes += read as u64;
			on_progress(read as u64);
		}

		// Close before dating the file: some network file systems stamp the
		// modification date again when buffered data is flushed on close.
		drop(target);
		File::options()
			.write(true)
			.open(partial)
			.and_then(|file| file.set_modified(modified))
			.map_err(Error::write(self.to))?;
		Ok(bytes)
	}
}

#[cfg(test)]
mod tests {
	use std::os::unix::fs::PermissionsExt;

	use super::*;
	use crate::engine::{
		Mode,
		tests::{Pair, Recorder},
	};

	#[test]
	fn copies_missing_files_creating_folders_on_the_way() {
		let pair = Pair::new();
		pair.in_source("2019/Urlaub/a.jpg", b"photo");

		pair.sync();

		assert_eq!(
			fs::read(pair.target.join("2019/Urlaub/a.jpg")).unwrap(),
			b"photo"
		);
	}

	#[test]
	fn replaces_different_files_with_the_source_version() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"new version");
		pair.in_target("a.jpg", b"old");

		pair.sync();

		assert_eq!(fs::read(pair.target.join("a.jpg")).unwrap(), b"new version");
	}

	#[test]
	fn leaves_files_that_exist_only_in_the_target_alone() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");
		pair.in_target("alt/keep.jpg", b"keep me");

		pair.sync();

		assert_eq!(fs::read(pair.target.join("alt/keep.jpg")).unwrap(), b"keep me");
		assert!(!pair.source.join("alt").exists(), "nothing flows back");
	}

	#[test]
	fn does_not_change_the_source() {
		let pair = Pair::new();
		let file = pair.in_source("a.jpg", b"photo");
		let before = fs::metadata(&file).unwrap().modified().unwrap();

		pair.sync();

		assert_eq!(Pair::files(&pair.source), ["a.jpg"]);
		assert_eq!(fs::read(&file).unwrap(), b"photo");
		assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), before);
	}

	#[test]
	fn copies_keep_the_modification_date_of_the_source() {
		let pair = Pair::new();
		let original = pair.in_source("a.jpg", b"photo");
		Pair::set_modified(&original, 123_456);

		pair.sync();

		assert_eq!(
			fs::metadata(pair.target.join("a.jpg")).unwrap().modified().unwrap(),
			fs::metadata(original).unwrap().modified().unwrap()
		);
	}

	#[test]
	fn comparing_again_after_a_sync_finds_nothing_left_to_copy() {
		let pair = Pair::new();
		pair.in_source("missing.jpg", b"1");
		pair.in_source("2019/different.jpg", b"new");
		pair.in_target("2019/different.jpg", b"old one");

		pair.sync();
		let after = pair.compare(Mode::Quick);

		assert_eq!(after.to_copy().count(), 0);
		assert_eq!(after.identical, 2);
	}

	#[test]
	fn leaves_no_temporary_files_behind() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");
		pair.in_source("2019/b.jpg", b"2");

		pair.sync();

		assert_eq!(Pair::files(&pair.target), ["2019/b.jpg", "a.jpg"]);
	}

	#[test]
	fn reports_how_much_was_copied() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"123");
		pair.in_source("b.jpg", b"12345");
		pair.in_target("only-target.jpg", b"1234567");

		let report = pair.sync();

		assert_eq!((report.copied, report.bytes), (2, 8));
		assert!(report.failed.is_empty());
	}

	#[test]
	fn a_file_that_cannot_be_read_fails_alone_and_the_rest_is_copied() {
		let pair = Pair::new();
		let unreadable = pair.in_source("a.jpg", b"new version");
		pair.in_target("a.jpg", b"old");
		pair.in_source("b.jpg", b"fine");
		let diff = pair.compare(Mode::Quick);
		fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000))
			.unwrap();

		let report = diff.sync(&AtomicBool::new(false), &Recorder::ignore).unwrap();

		assert!(matches!(
			&report.failed[..],
			[Error::Read { path, .. }] if *path == unreadable
		));
		assert_eq!(report.copied, 1);
		assert_eq!(fs::read(pair.target.join("b.jpg")).unwrap(), b"fine");
		assert_eq!(
			fs::read(pair.target.join("a.jpg")).unwrap(),
			b"old",
			"the old file survives"
		);
		assert_eq!(Pair::files(&pair.target), ["a.jpg", "b.jpg"]);
	}

	#[test]
	fn a_file_that_cannot_be_written_fails_alone() {
		let pair = Pair::new();
		pair.in_source("gesperrt/a.jpg", b"1");
		pair.in_source("b.jpg", b"2");
		let locked = pair.target.join("gesperrt");
		fs::create_dir(&locked).unwrap();
		let diff = pair.compare(Mode::Quick);
		fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();

		let report = diff.sync(&AtomicBool::new(false), &Recorder::ignore).unwrap();
		fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

		let blocked = pair.target.join("gesperrt/a.jpg");
		assert!(
			matches!(
				&report.failed[..],
				[Error::Write { path, .. }] if *path == blocked
			),
			"the failure names the photo, not the temporary copy: {:?}",
			report.failed
		);
		assert_eq!(report.copied, 1);
	}

	#[test]
	fn stops_without_recreating_the_target_when_it_has_vanished() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");
		let diff = pair.compare(Mode::Quick);
		fs::remove_dir_all(&pair.target).unwrap();

		let result = diff.sync(&AtomicBool::new(false), &Recorder::ignore);

		assert!(matches!(
			result,
			Err(Error::FolderUnavailable { path }) if path == pair.target
		));
		assert!(
			!pair.target.exists(),
			"an unmounted drive must not be replaced by a local folder"
		);
	}

	#[test]
	fn stops_when_the_source_has_vanished() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");
		let diff = pair.compare(Mode::Quick);
		fs::remove_dir_all(&pair.source).unwrap();

		let result = diff.sync(&AtomicBool::new(false), &Recorder::ignore);

		assert!(matches!(
			result,
			Err(Error::FolderUnavailable { path }) if path == pair.source
		));
	}

	#[test]
	fn stops_when_cancelled_before_copying_anything() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");

		let result =
			pair.compare(Mode::Quick).sync(&AtomicBool::new(true), &Recorder::ignore);

		assert!(matches!(result, Err(Error::Cancelled)));
		assert!(Pair::files(&pair.target).is_empty());
	}

	#[test]
	fn cancelling_in_the_middle_of_a_file_keeps_the_old_target_and_no_leftovers()
	{
		let pair = Pair::new();
		pair.in_source("big.mov", &vec![1u8; 3 * CHUNK_SIZE]);
		pair.in_target("big.mov", b"old");
		let diff = pair.compare(Mode::Quick);
		let cancel = AtomicBool::new(false);

		let result = diff.sync(&cancel, &|progress| {
			if matches!(progress, Progress::Copying { bytes_done, .. } if bytes_done > 0)
			{
				cancel.store(true, Ordering::Relaxed);
			}
		});

		assert!(matches!(result, Err(Error::Cancelled)));
		assert_eq!(fs::read(pair.target.join("big.mov")).unwrap(), b"old");
		assert_eq!(Pair::files(&pair.target), ["big.mov"]);
	}

	#[test]
	fn reports_files_bytes_and_the_folder_being_copied() {
		let pair = Pair::new();
		pair.in_source("2019/Urlaub/a.jpg", b"1234");
		let recorder = Recorder::default();

		pair
			.compare(Mode::Quick)
			.sync(&AtomicBool::new(false), &|progress| recorder.record(progress))
			.unwrap();

		let events = recorder.events();
		let copying = |done, bytes_done| Progress::Copying {
			done,
			total: 1,
			bytes_done,
			bytes_total: 4,
			folder: "2019/Urlaub".into(),
		};
		assert_eq!(events.first(), Some(&copying(0, 0)));
		assert_eq!(events.last(), Some(&copying(1, 4)));
	}

	#[test]
	fn an_unfinished_copy_from_an_earlier_run_is_overwritten() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"photo");
		pair.in_target("a.jpg.filesync-partial", b"half of an older attempt");

		pair.sync();

		assert_eq!(Pair::files(&pair.target), ["a.jpg"]);
		assert_eq!(fs::read(pair.target.join("a.jpg")).unwrap(), b"photo");
	}
}
