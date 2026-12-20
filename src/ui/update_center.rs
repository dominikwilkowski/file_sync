//! What the app knows about updates, shared by everything that shows it:
//! the note on the main screen and the About window.

use std::{sync::Arc, time::Duration};

use gpui::{AppContext, Context, Task};

use crate::update::{Error, Release, Updates};

/// Where things stand with updates.
#[derive(Debug)]
pub enum UpdateState {
	/// Nothing to report.
	Quiet,
	/// A check the user asked for is running.
	Checking,
	/// A check the user asked for found nothing newer.
	UpToDate,
	/// A check the user asked for did not get through.
	CheckFailed(Error),
	/// A newer release is waiting for the user to say go.
	Available(Release),
	Installing(Release),
	InstallFailed(Release, Error),
}

pub struct UpdateCenter {
	/// `None` when the app has nowhere to get updates from.
	updates: Option<Arc<dyn Updates>>,
	pub(super) state: UpdateState,
	/// True while the app does something an update must not interrupt.
	busy: bool,
	_watch: Task<()>,
}

impl UpdateCenter {
	/// How often the app looks for a newer release by itself, the first
	/// time being right at the start.
	pub(super) const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

	pub fn new(
		updates: Option<Arc<dyn Updates>>,
		cx: &mut Context<Self>,
	) -> Self {
		Self {
			updates,
			state: UpdateState::Quiet,
			busy: false,
			_watch: Self::watch(cx),
		}
	}

	/// Looks for a newer release now and then once every interval.
	fn watch(cx: &mut Context<Self>) -> Task<()> {
		cx.spawn(async move |this, cx| {
			loop {
				let looked = this.update(cx, |this, cx| this.check(false, cx));
				if looked.is_err() {
					break;
				}
				cx.background_executor().timer(Self::INTERVAL).await;
			}
		})
	}

	/// Whether this copy of the app can replace itself, as opposed to only
	/// pointing at the download page.
	pub fn can_install(&self) -> bool {
		self.updates.as_ref().is_some_and(|updates| updates.can_install())
	}

	/// The page a person downloads the latest release from.
	pub fn download_page(&self) -> Option<String> {
		self.updates.as_ref().map(|updates| updates.download_page())
	}

	pub fn is_busy(&self) -> bool {
		self.busy
	}

	/// Tells the centre that work is running which an update would cut off.
	pub fn set_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
		self.busy = busy;
		cx.notify();
	}

	/// Looks for a newer release because the user asked, and reports the
	/// outcome whatever it is.
	pub fn check_now(&mut self, cx: &mut Context<Self>) {
		self.check(true, cx);
	}

	/// Looks for a newer release. A check the user `asked` for shows that
	/// it is running and how it ended; the app's own check only speaks up
	/// when it finds something, and never over an update in progress.
	fn check(&mut self, asked: bool, cx: &mut Context<Self>) {
		let Some(updates) = self.updates.clone() else {
			return;
		};
		if matches!(self.state, UpdateState::Checking | UpdateState::Installing(_))
		{
			return;
		}
		if asked {
			self.state = UpdateState::Checking;
			cx.notify();
		}

		let looking = cx.background_spawn(async move { updates.check() });
		cx.spawn(async move |this, cx| {
			let found = looking.await;
			this
				.update(cx, |this, cx| {
					let waiting_on_user = matches!(
						this.state,
						UpdateState::Installing(_) | UpdateState::InstallFailed(..)
					);
					this.state = match found {
						_ if waiting_on_user => return,
						Ok(Some(release)) => UpdateState::Available(release),
						Ok(None) if asked => UpdateState::UpToDate,
						Err(error) if asked => UpdateState::CheckFailed(error),
						_ => return,
					};
					cx.notify();
				})
				.ok();
		})
		.detach();
	}

	/// Installs the release on offer and starts the app again. Does nothing
	/// while the app is busy.
	pub fn install(&mut self, cx: &mut Context<Self>) {
		let release = match self.state {
			UpdateState::Available(release)
			| UpdateState::InstallFailed(release, _) => release,
			_ => return,
		};
		let Some(updates) = self.updates.clone() else {
			return;
		};
		if self.busy || !updates.can_install() {
			return;
		}
		self.state = UpdateState::Installing(release);
		cx.notify();

		let installing = cx.background_spawn(async move {
			updates.install(release)?;
			updates.relaunch()
		});
		cx.spawn(async move |this, cx| {
			let installed = installing.await;
			this
				.update(cx, |this, cx| match installed {
					// The new version is starting; this one steps aside.
					Ok(()) => cx.quit(),
					Err(error) => {
						this.state = UpdateState::InstallFailed(release, error);
						cx.notify();
					},
				})
				.ok();
		})
		.detach();
	}

	/// Puts the offer away until the next check finds it again.
	pub fn postpone(&mut self, cx: &mut Context<Self>) {
		if matches!(
			self.state,
			UpdateState::Available(_) | UpdateState::InstallFailed(..)
		) {
			self.state = UpdateState::Quiet;
			cx.notify();
		}
	}
}

#[cfg(feature = "preview")]
impl UpdateCenter {
	/// A centre held in one state, with nothing running behind it.
	pub(super) fn frozen(
		state: UpdateState,
		installable: bool,
		busy: bool,
	) -> Self {
		Self {
			updates: Some(Arc::new(Frozen { installable })),
			state,
			busy,
			_watch: Task::ready(()),
		}
	}
}

/// An updater that never does anything, for showing the screen in a state.
#[cfg(feature = "preview")]
struct Frozen {
	installable: bool,
}

#[cfg(feature = "preview")]
impl Updates for Frozen {
	fn check(&self) -> Result<Option<Release>, Error> {
		Ok(None)
	}

	fn can_install(&self) -> bool {
		self.installable
	}

	fn install(&self, _: Release) -> Result<(), Error> {
		Err(Error::NotInstallable)
	}

	fn relaunch(&self) -> Result<(), Error> {
		Err(Error::NotInstallable)
	}

	fn download_page(&self) -> String {
		env!("CARGO_PKG_REPOSITORY").into()
	}
}

#[cfg(test)]
mod tests {
	use gpui::{Entity, TestAppContext};

	use super::*;
	use crate::ui::tests::FakeUpdates;

	impl UpdateCenter {
		/// A centre backed by `updates`, after its first check.
		fn started(
			updates: &Arc<FakeUpdates>,
			cx: &mut TestAppContext,
		) -> Entity<Self> {
			let updates: Arc<dyn Updates> = updates.clone();
			let center = cx.new(|cx| Self::new(Some(updates), cx));
			cx.run_until_parked();
			center
		}
	}

	#[gpui::test]
	fn looks_for_a_release_at_the_start_and_offers_what_it_finds(
		cx: &mut TestAppContext,
	) {
		let updates = FakeUpdates::offering(Release::of(1, 2, 0));

		let center = UpdateCenter::started(&updates, cx);

		center.read_with(cx, |center, _| {
			assert!(matches!(
				center.state,
				UpdateState::Available(release) if release == Release::of(1, 2, 0)
			));
		});
	}

	#[gpui::test]
	fn says_nothing_when_the_app_is_up_to_date(cx: &mut TestAppContext) {
		let updates = FakeUpdates::up_to_date();

		let center = UpdateCenter::started(&updates, cx);

		assert_eq!(updates.checks(), 1);
		center.read_with(cx, |center, _| {
			assert!(matches!(center.state, UpdateState::Quiet));
		});
	}

	#[gpui::test]
	fn says_nothing_when_its_own_check_fails(cx: &mut TestAppContext) {
		let updates = FakeUpdates::up_to_date();
		updates.go_offline(true);

		let center = UpdateCenter::started(&updates, cx);

		center.read_with(cx, |center, _| {
			assert!(matches!(center.state, UpdateState::Quiet));
		});
	}

	#[gpui::test]
	fn looks_again_every_day(cx: &mut TestAppContext) {
		let updates = FakeUpdates::up_to_date();
		let center = UpdateCenter::started(&updates, cx);

		updates.publish(Release::of(1, 1, 0));
		cx.executor().advance_clock(UpdateCenter::INTERVAL);
		cx.run_until_parked();

		assert_eq!(updates.checks(), 2);
		center.read_with(cx, |center, _| {
			assert!(matches!(center.state, UpdateState::Available(_)));
		});
	}

	#[gpui::test]
	fn a_check_by_hand_says_when_the_app_is_up_to_date(cx: &mut TestAppContext) {
		let updates = FakeUpdates::up_to_date();
		let center = UpdateCenter::started(&updates, cx);

		center.update(cx, |center, cx| center.check_now(cx));
		center.read_with(cx, |center, _| {
			assert!(matches!(center.state, UpdateState::Checking));
		});
		cx.run_until_parked();

		assert_eq!(updates.checks(), 2);
		center.read_with(cx, |center, _| {
			assert!(matches!(center.state, UpdateState::UpToDate));
		});
	}

	#[gpui::test]
	fn a_check_by_hand_says_when_it_did_not_get_through(cx: &mut TestAppContext) {
		let updates = FakeUpdates::up_to_date();
		let center = UpdateCenter::started(&updates, cx);
		updates.go_offline(true);

		center.update(cx, |center, cx| center.check_now(cx));
		cx.run_until_parked();

		center.read_with(cx, |center, _| {
			assert!(matches!(
				center.state,
				UpdateState::CheckFailed(Error::Unreachable(_))
			));
		});
	}

	#[gpui::test]
	fn a_check_by_hand_offers_what_it_finds(cx: &mut TestAppContext) {
		let updates = FakeUpdates::up_to_date();
		let center = UpdateCenter::started(&updates, cx);
		updates.publish(Release::of(2, 0, 0));

		center.update(cx, |center, cx| center.check_now(cx));
		cx.run_until_parked();

		center.read_with(cx, |center, _| {
			assert!(matches!(center.state, UpdateState::Available(_)));
		});
	}

	#[gpui::test]
	fn nothing_is_installed_until_the_user_says_so(cx: &mut TestAppContext) {
		let updates = FakeUpdates::offering(Release::of(1, 2, 0));

		UpdateCenter::started(&updates, cx);
		cx.executor().advance_clock(UpdateCenter::INTERVAL);
		cx.run_until_parked();

		assert!(updates.installed().is_empty());
		assert!(!updates.relaunched());
	}

	#[gpui::test]
	fn installing_replaces_the_app_and_starts_it_again(cx: &mut TestAppContext) {
		let updates = FakeUpdates::offering(Release::of(1, 2, 0));
		let center = UpdateCenter::started(&updates, cx);

		center.update(cx, |center, cx| center.install(cx));
		center.read_with(cx, |center, _| {
			assert!(matches!(center.state, UpdateState::Installing(_)));
		});
		cx.run_until_parked();

		assert_eq!(updates.installed(), [Release::of(1, 2, 0)]);
		assert!(updates.relaunched());
	}

	#[gpui::test]
	fn a_failed_install_is_reported_and_can_be_tried_again(
		cx: &mut TestAppContext,
	) {
		let updates = FakeUpdates::offering(Release::of(1, 2, 0));
		let center = UpdateCenter::started(&updates, cx);
		updates.go_offline(true);

		center.update(cx, |center, cx| center.install(cx));
		cx.run_until_parked();

		center.read_with(cx, |center, _| {
			assert!(matches!(
				center.state,
				UpdateState::InstallFailed(_, Error::Unreachable(_))
			));
		});
		assert!(!updates.relaunched());

		updates.go_offline(false);
		center.update(cx, |center, cx| center.install(cx));
		cx.run_until_parked();

		assert_eq!(updates.installed(), [Release::of(1, 2, 0)]);
		assert!(updates.relaunched());
	}

	#[gpui::test]
	fn nothing_is_installed_while_the_app_is_busy(cx: &mut TestAppContext) {
		let updates = FakeUpdates::offering(Release::of(1, 2, 0));
		let center = UpdateCenter::started(&updates, cx);

		center.update(cx, |center, cx| {
			center.set_busy(true, cx);
			center.install(cx);
		});
		cx.run_until_parked();

		assert!(updates.installed().is_empty());
		center.read_with(cx, |center, _| {
			assert!(center.is_busy());
			assert!(matches!(center.state, UpdateState::Available(_)));
		});
	}

	#[gpui::test]
	fn a_copy_that_cannot_replace_itself_only_points_at_the_download(
		cx: &mut TestAppContext,
	) {
		let updates = FakeUpdates::not_installable(Release::of(1, 2, 0));
		let center = UpdateCenter::started(&updates, cx);

		center.update(cx, |center, cx| center.install(cx));
		cx.run_until_parked();

		assert!(updates.installed().is_empty());
		center.read_with(cx, |center, _| {
			assert!(!center.can_install());
			assert!(matches!(center.state, UpdateState::Available(_)));
			assert_eq!(
				center.download_page().as_deref(),
				Some("https://example.com/releases/latest")
			);
		});
	}

	#[gpui::test]
	fn a_postponed_offer_comes_back_with_the_next_check(cx: &mut TestAppContext) {
		let updates = FakeUpdates::offering(Release::of(1, 2, 0));
		let center = UpdateCenter::started(&updates, cx);

		center.update(cx, |center, cx| center.postpone(cx));
		center.read_with(cx, |center, _| {
			assert!(matches!(center.state, UpdateState::Quiet));
		});

		cx.executor().advance_clock(UpdateCenter::INTERVAL);
		cx.run_until_parked();
		center.read_with(cx, |center, _| {
			assert!(matches!(center.state, UpdateState::Available(_)));
		});
	}

	#[gpui::test]
	fn its_own_check_does_not_disturb_a_running_install(cx: &mut TestAppContext) {
		let updates = FakeUpdates::offering(Release::of(1, 2, 0));
		let center = UpdateCenter::started(&updates, cx);
		updates.go_offline(true);
		center.update(cx, |center, cx| center.install(cx));
		cx.run_until_parked();

		updates.go_offline(false);
		cx.executor().advance_clock(UpdateCenter::INTERVAL);
		cx.run_until_parked();

		center.read_with(cx, |center, _| {
			assert!(
				matches!(center.state, UpdateState::InstallFailed(..)),
				"the failure stays on screen until the user acts on it"
			);
		});
	}

	#[gpui::test]
	fn without_anywhere_to_get_updates_nothing_happens(cx: &mut TestAppContext) {
		let center = cx.new(|cx| UpdateCenter::new(None, cx));
		cx.run_until_parked();

		center.update(cx, |center, cx| {
			center.check_now(cx);
			center.install(cx);
		});
		cx.run_until_parked();

		center.read_with(cx, |center, _| {
			assert!(matches!(center.state, UpdateState::Quiet));
			assert!(!center.can_install());
			assert_eq!(center.download_page(), None);
		});
	}
}
