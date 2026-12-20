use std::{
	fs::{self, File},
	io::{self, Read, Write},
	path::{Path, PathBuf},
};

use super::{
	CHUNK_SIZE, Diff, Error, Progress, SystemFiles, Watch, alias::Alias,
	compare::DiffEntry, progress::Tally,
};

/// What a sync did.
#[derive(Debug, Default)]
pub struct SyncReport {
	pub copied: usize,
	pub bytes: u64,
	/// Files that could not be copied. The rest of the run carried on.
	pub failed: Vec<Error>,
}

impl SyncReport {
	/// Takes in how one file went. Only being cancelled ends the run.
	fn note(&mut self, copied: Result<u64, Error>) -> Result<(), Error> {
		match copied {
			Ok(bytes) => {
				self.copied += 1;
				self.bytes += bytes;
			},
			Err(Error::Cancelled) => return Err(Error::Cancelled),
			Err(failure) => self.failed.push(failure),
		}
		Ok(())
	}
}

impl Diff {
	/// Copies every selected missing or different file from the source into
	/// the target.
	///
	/// Reads only from the source and never deletes anything in the target.
	pub fn sync(&self, watch: Watch) -> Result<SyncReport, Error> {
		let mut outcome = SyncReport::default();
		let mut tally = Tally::new(
			watch,
			Progress::Copying,
			self.files_to_copy(),
			self.bytes_to_copy(),
		);
		// Finder aliases go last: what they point at has to be in the target
		// before an alias can point at it there.
		let mut aliases = Vec::new();

		for entry in self.to_copy() {
			self.folders_present()?;
			tally.begin(entry.folder());
			let copied = match FileCopy::of(entry).run(&mut tally) {
				Ok(Copied::Later(alias)) => {
					aliases.push((entry, alias));
					continue;
				},
				Ok(Copied::Now(bytes)) => Ok(bytes),
				Err(failure) => Err(failure),
			};
			tally.end(entry.size);
			outcome.note(copied)?;
		}

		for (entry, alias) in aliases {
			self.folders_present()?;
			tally.watch.proceed()?;
			tally.begin(entry.folder());
			let alias = alias.moved(&self.source, &self.target);
			let copy = FileCopy::of(entry);
			let copied = copy
				.place(|partial| alias.write(partial).map_err(Error::write(copy.to)));
			tally.end(entry.size);
			outcome.note(copied)?;
		}
		Ok(outcome)
	}

	/// A drive that went away must stop the run, and must never be replaced
	/// by a freshly created local folder of the same name.
	fn folders_present(&self) -> Result<(), Error> {
		match [&self.source, &self.target].into_iter().find(|root| !root.is_dir()) {
			Some(gone) => Err(Error::FolderUnavailable { path: gone.clone() }),
			None => Ok(()),
		}
	}
}

/// What became of a file that was to be copied.
enum Copied {
	/// It is in the target, with so many bytes.
	Now(u64),
	/// It is a Finder alias, which is written once everything else is.
	Later(Alias),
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

impl<'a> FileCopy<'a> {
	fn of(entry: &'a DiffEntry) -> Self {
		Self {
			from: &entry.source_file,
			to: &entry.target_file,
		}
	}

	/// Copies the file and returns the number of bytes written, unless the
	/// file turns out to be a Finder alias; that is handed back unwritten.
	fn run(&self, tally: &mut Tally) -> Result<Copied, Error> {
		// Open the source first so that an unreadable file creates no folders.
		let mut source = File::open(self.from).map_err(Error::read(self.from))?;
		let mut chunk = vec![0; CHUNK_SIZE];
		let start = self.read(&mut source, &mut chunk, tally)?;
		if let Some(alias) = Alias::read(self.from, &chunk[..start]) {
			return Ok(Copied::Later(alias));
		}

		let copied = self.place(|partial| {
			let mut target = File::create(partial).map_err(Error::write(self.to))?;
			let (mut read, mut bytes) = (start, 0);
			while read > 0 {
				target.write_all(&chunk[..read]).map_err(Error::write(self.to))?;
				bytes += read as u64;
				tally.add(read as u64);
				read = self.read(&mut source, &mut chunk, tally)?;
			}
			Ok(bytes)
		});
		copied.map(Copied::Now)
	}

	/// Reads the next chunk of the source, unless the run was told to stop.
	/// Nothing read means the file has ended.
	fn read(
		&self,
		source: &mut File,
		chunk: &mut [u8],
		tally: &Tally,
	) -> Result<usize, Error> {
		loop {
			tally.watch.proceed()?;
			match source.read(chunk) {
				Err(error) if error.kind() == io::ErrorKind::Interrupted => {},
				read => return read.map_err(Error::read(self.from)),
			}
		}
	}

	/// Puts a file in place: `write` makes it under the temporary name it is
	/// given and says how large it is; it then gets the date of the source
	/// and its real name. Failures name the real destination, which is what
	/// the user knows.
	fn place(
		&self,
		write: impl FnOnce(&Path) -> Result<u64, Error>,
	) -> Result<u64, Error> {
		let partial = self.partial();
		let placed = self.stage(&partial, write).and_then(|bytes| {
			fs::rename(&partial, self.to)
				.map(|()| bytes)
				.map_err(Error::write(self.to))
		});
		if placed.is_err() {
			// Best effort: scans skip a leftover and the next run overwrites it.
			let _ = fs::remove_file(&partial);
		}
		placed
	}

	/// The temporary neighbour of the destination.
	fn partial(&self) -> PathBuf {
		let mut name = self.to.file_name().unwrap_or_default().to_owned();
		name.push(SystemFiles::PARTIAL_SUFFIX);
		self.to.with_file_name(name)
	}

	/// Has `write` make the file at `partial` and dates it like the source.
	fn stage(
		&self,
		partial: &Path,
		write: impl FnOnce(&Path) -> Result<u64, Error>,
	) -> Result<u64, Error> {
		let modified = fs::metadata(self.from)
			.and_then(|metadata| metadata.modified())
			.map_err(Error::read(self.from))?;
		if let Some(folder) = partial.parent() {
			fs::create_dir_all(folder).map_err(Error::write(self.to))?;
		}
		let bytes = write(partial)?;

		// The file is closed by now. Dating it earlier would not last: some
		// network file systems stamp the modification date again when
		// buffered data is flushed on close.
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
	use std::{
		os::unix::fs::PermissionsExt,
		sync::atomic::{AtomicBool, Ordering},
	};

	use super::*;
	use crate::engine::{
		Mode, Transfer,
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
	fn leaves_out_what_was_deselected() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");
		pair.in_source("Mediathek/b.jpg", b"22");
		pair.in_source("Mediathek/tief/c.jpg", b"333");
		pair.in_source("z.jpg", b"4444");
		let mut diff = pair.compare(Mode::Quick);
		let recorder = Recorder::default();

		diff.findings[0].selected = false;
		diff.findings[1].selected = false;
		let report = diff
			.sync(Watch::reporting(&|progress| recorder.record(progress)))
			.unwrap();

		assert_eq!(Pair::files(&pair.target), ["z.jpg"]);
		assert_eq!((report.copied, report.bytes), (1, 4));
		assert!(matches!(
			recorder.events().last(),
			Some(Progress::Copying(copy)) if (copy.total, copy.bytes_total) == (1, 4)
		));
	}

	#[test]
	fn an_alias_into_the_source_points_into_the_target_once_copied() {
		let pair = Pair::new();
		let folder = pair.in_source("z/Arbeiten/a.jpg", b"1");
		pair.alias_in_source("to-folder", folder.parent().unwrap());
		pair.alias_in_source("z/to-file", &folder);

		let report = pair.sync();

		assert_eq!((report.copied, report.failed.len()), (3, 0));
		assert_eq!(
			Pair::original(&pair.target.join("to-folder")),
			Some(Pair::real(pair.target.join("z/Arbeiten")))
		);
		assert_eq!(
			Pair::original(&pair.target.join("z/to-file")),
			Some(Pair::real(pair.target.join("z/Arbeiten/a.jpg")))
		);
	}

	#[test]
	fn an_alias_pointing_outside_the_source_keeps_pointing_there() {
		let pair = Pair::new();
		let elsewhere = Pair::write(&pair.beside("elsewhere"), "a.jpg", b"1");
		pair.alias_in_source("alias", &elsewhere);

		pair.sync();

		assert_eq!(
			Pair::original(&pair.target.join("alias")),
			Some(Pair::real(elsewhere))
		);
	}

	#[test]
	fn an_alias_whose_original_was_left_out_is_copied_as_it_is() {
		let pair = Pair::new();
		let original = pair.in_source("Arbeiten/a.jpg", b"1");
		pair.alias_in_source("alias", &original);
		let mut diff = pair.compare(Mode::Quick);

		diff.findings[0].selected = false;
		let report = diff.sync(Watch::idle()).unwrap();

		assert_eq!((report.copied, report.failed.len()), (1, 0));
		assert_eq!(Pair::files(&pair.target), ["alias"]);
		assert_eq!(
			Pair::original(&pair.target.join("alias")),
			Some(Pair::real(original))
		);
	}

	#[test]
	fn an_alias_to_something_that_is_gone_is_copied_as_it_is() {
		let pair = Pair::new();
		let original = pair.in_source("a.jpg", b"1");
		pair.alias_in_source("alias", &original);
		fs::remove_file(original).unwrap();

		pair.sync();

		assert_eq!(Pair::original(&pair.target.join("alias")), None);
	}

	#[test]
	fn an_alias_that_arrived_as_plain_bytes_is_made_an_alias_again() {
		let pair = Pair::new();
		let original = pair.in_source("a.jpg", b"1");
		let alias = pair.alias_in_source("alias", &original);
		pair.in_target("a.jpg", b"1");
		pair.in_target("alias", &fs::read(alias).unwrap());

		pair.compare(Mode::Thorough).sync(Watch::idle()).unwrap();

		assert_eq!(
			Pair::original(&pair.target.join("alias")),
			Some(Pair::real(pair.target.join("a.jpg")))
		);
	}

	#[test]
	fn a_copied_alias_keeps_its_date_and_leaves_no_temporary_files() {
		let pair = Pair::new();
		let original = pair.in_source("a.jpg", b"1");
		let alias = pair.alias_in_source("alias", &original);

		pair.sync();

		assert_eq!(
			fs::metadata(pair.target.join("alias")).unwrap().modified().unwrap(),
			fs::metadata(alias).unwrap().modified().unwrap()
		);
		assert_eq!(Pair::files(&pair.target), ["a.jpg", "alias"]);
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

		let report = diff.sync(Watch::idle()).unwrap();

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

		let report = diff.sync(Watch::idle()).unwrap();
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

		let result = diff.sync(Watch::idle());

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

		let result = diff.sync(Watch::idle());

		assert!(matches!(
			result,
			Err(Error::FolderUnavailable { path }) if path == pair.source
		));
	}

	#[test]
	fn stops_when_cancelled_before_copying_anything() {
		let pair = Pair::new();
		pair.in_source("a.jpg", b"1");

		let result = pair.compare(Mode::Quick).sync(Watch::stopped());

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

		let result = diff.sync(Watch::new(&cancel, &|progress| {
			if matches!(progress, Progress::Copying(copy) if copy.bytes_done > 0) {
				cancel.store(true, Ordering::Relaxed);
			}
		}));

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
			.sync(Watch::reporting(&|progress| recorder.record(progress)))
			.unwrap();

		let events = recorder.events();
		let copying = |done, bytes_done| {
			Progress::Copying(Transfer {
				done,
				total: 1,
				bytes_done,
				bytes_total: 4,
				folder: "2019/Urlaub".into(),
			})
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
