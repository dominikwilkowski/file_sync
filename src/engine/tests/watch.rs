use std::sync::atomic::AtomicBool;

use crate::engine::{Watch, progress::Report};

/// Ready-made watches for tests.
impl<'a> Watch<'a> {
	/// Lets the work run and listens to nothing.
	pub fn idle() -> Self {
		Self::reporting(&|_| {})
	}

	/// Lets the work run and hands its progress to `report`.
	pub fn reporting(report: Report<'a>) -> Self {
		static CARRY_ON: AtomicBool = AtomicBool::new(false);
		Self::new(&CARRY_ON, report)
	}

	/// Has been told to stop before the work began.
	pub fn stopped() -> Self {
		static STOP: AtomicBool = AtomicBool::new(true);
		Self::new(&STOP, &|_| {})
	}
}
