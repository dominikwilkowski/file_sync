/// Which of the two folders an event is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
	Source,
	Target,
}

/// Where a running operation currently is. `folder` is relative to the
/// chosen root; an empty string means the root itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
	Scanning {
		side: Side,
		files: usize,
		folder: String,
	},
	Verifying {
		done: usize,
		total: usize,
		bytes_done: u64,
		bytes_total: u64,
		folder: String,
	},
	Copying {
		done: usize,
		total: usize,
		bytes_done: u64,
		bytes_total: u64,
		folder: String,
	},
}

/// Callback the engine reports progress through. It is called from worker
/// threads, so it has to be `Sync`.
pub type Report<'a> = &'a (dyn Fn(Progress) + Sync);
