use std::sync::{
	Arc, Mutex,
	atomic::{AtomicBool, AtomicUsize, Ordering},
};

use crate::update::{Error, Release, Updates};

/// An updater that finds and does what a test tells it to, and remembers
/// what was asked of it.
pub struct FakeUpdates {
	/// The release a check finds, if any.
	pub finds: Mutex<Option<Release>>,
	/// When set, checks and installs fail as if there were no network.
	pub offline: AtomicBool,
	/// Whether this copy can replace itself.
	pub installable: bool,
	pub checks: AtomicUsize,
	pub installed: Mutex<Vec<Release>>,
	pub relaunched: AtomicBool,
}

impl FakeUpdates {
	/// An installed copy for which no newer release exists.
	pub fn up_to_date() -> Arc<Self> {
		Arc::new(Self {
			finds: Mutex::new(None),
			offline: AtomicBool::new(false),
			installable: true,
			checks: AtomicUsize::new(0),
			installed: Mutex::new(Vec::new()),
			relaunched: AtomicBool::new(false),
		})
	}

	/// An installed copy for which `release` is waiting.
	pub fn offering(release: Release) -> Arc<Self> {
		let updates = Self::up_to_date();
		updates.publish(release);
		updates
	}

	/// A copy that finds `release` but cannot replace itself.
	pub fn not_installable(release: Release) -> Arc<Self> {
		Arc::new(Self {
			finds: Mutex::new(Some(release)),
			installable: false,
			..Arc::into_inner(Self::up_to_date()).unwrap()
		})
	}

	/// From now on, checks find `release`.
	pub fn publish(&self, release: Release) {
		*self.finds.lock().unwrap() = Some(release);
	}

	pub fn go_offline(&self, offline: bool) {
		self.offline.store(offline, Ordering::Relaxed);
	}

	pub fn checks(&self) -> usize {
		self.checks.load(Ordering::Relaxed)
	}

	pub fn installed(&self) -> Vec<Release> {
		self.installed.lock().unwrap().clone()
	}

	pub fn relaunched(&self) -> bool {
		self.relaunched.load(Ordering::Relaxed)
	}

	fn reach(&self) -> Result<(), Error> {
		match self.offline.load(Ordering::Relaxed) {
			true => Err(Error::Unreachable("no network in this test".into())),
			false => Ok(()),
		}
	}
}

impl Updates for FakeUpdates {
	fn check(&self) -> Result<Option<Release>, Error> {
		self.checks.fetch_add(1, Ordering::Relaxed);
		self.reach()?;
		Ok(*self.finds.lock().unwrap())
	}

	fn can_install(&self) -> bool {
		self.installable
	}

	fn install(&self, release: Release) -> Result<(), Error> {
		self.reach()?;
		self.installed.lock().unwrap().push(release);
		Ok(())
	}

	fn relaunch(&self) -> Result<(), Error> {
		self.relaunched.store(true, Ordering::Relaxed);
		Ok(())
	}

	fn download_page(&self) -> String {
		"https://example.com/releases/latest".into()
	}
}
