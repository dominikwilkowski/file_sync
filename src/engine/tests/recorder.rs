use std::sync::Mutex;

use crate::engine::Progress;

/// Collects progress events for assertions.
#[derive(Default)]
pub struct Recorder(Mutex<Vec<Progress>>);

impl Recorder {
	/// A progress callback for tests that do not care.
	pub fn ignore(_: Progress) {}

	pub fn record(&self, progress: Progress) {
		self.0.lock().unwrap().push(progress);
	}

	pub fn events(&self) -> Vec<Progress> {
		self.0.lock().unwrap().clone()
	}
}
