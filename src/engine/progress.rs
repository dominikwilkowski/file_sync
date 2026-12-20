use std::sync::atomic::{AtomicBool, Ordering};

use super::Error;

/// Which of the two folders an event is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
	Source,
	Target,
}

/// How far a run over many files has come: verifying them or copying them.
/// `folder` is relative to the chosen root; an empty string means the root
/// itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Transfer {
	pub done: usize,
	pub total: usize,
	pub bytes_done: u64,
	pub bytes_total: u64,
	pub folder: String,
}

impl Transfer {
	/// Share of the work that is done, by bytes, or by files when every
	/// file is empty.
	pub fn fraction(&self) -> f32 {
		if self.bytes_total > 0 {
			self.bytes_done as f32 / self.bytes_total as f32
		} else if self.total > 0 {
			self.done as f32 / self.total as f32
		} else {
			0.0
		}
	}
}

/// Where a running operation currently is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
	Scanning {
		side: Side,
		files: usize,
		folder: String,
	},
	Verifying(Transfer),
	Copying(Transfer),
}

/// Callback the engine reports progress through. It is called from worker
/// threads, so it has to be `Sync`.
pub type Report<'a> = &'a (dyn Fn(Progress) + Sync);

/// What every engine operation is handed: a way to be told to stop, and a
/// place to say how far it has come.
#[derive(Clone, Copy)]
pub struct Watch<'a> {
	cancel: &'a AtomicBool,
	report: Report<'a>,
}

impl<'a> Watch<'a> {
	pub fn new(cancel: &'a AtomicBool, report: Report<'a>) -> Self {
		Self { cancel, report }
	}

	/// Fails with `Cancelled` once the operation has been told to stop.
	/// Called between files and between chunks of a file.
	pub fn proceed(&self) -> Result<(), Error> {
		match self.cancel.load(Ordering::Relaxed) {
			true => Err(Error::Cancelled),
			false => Ok(()),
		}
	}

	pub fn report(&self, progress: Progress) {
		(self.report)(progress);
	}
}

/// Keeps count for a run over many files and reports every step of it.
pub(super) struct Tally<'a> {
	pub watch: Watch<'a>,
	/// What the run is doing: `Progress::Verifying` or `Progress::Copying`.
	step: fn(Transfer) -> Progress,
	transfer: Transfer,
	/// The bytes of all files that are finished.
	settled: u64,
}

impl<'a> Tally<'a> {
	pub fn new(
		watch: Watch<'a>,
		step: fn(Transfer) -> Progress,
		total: usize,
		bytes_total: u64,
	) -> Self {
		let transfer = Transfer {
			total,
			bytes_total,
			..Transfer::default()
		};
		Self {
			watch,
			step,
			transfer,
			settled: 0,
		}
	}

	/// Starts on a file in `folder`.
	pub fn begin(&mut self, folder: &str) {
		self.transfer.folder = folder.to_owned();
		self.say();
	}

	/// So many more bytes of the current file are dealt with.
	pub fn add(&mut self, bytes: u64) {
		self.transfer.bytes_done += bytes;
		self.say();
	}

	/// The current file is finished. It counts with its full `size`
	/// whatever happened to it, so that the total stays right when a file
	/// fails or turns out different half way through.
	pub fn end(&mut self, size: u64) {
		self.settled += size;
		self.transfer.bytes_done = self.settled;
		self.transfer.done += 1;
		self.say();
	}

	fn say(&self) {
		self.watch.report((self.step)(self.transfer.clone()));
	}
}
