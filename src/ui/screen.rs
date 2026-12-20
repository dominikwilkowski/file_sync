//! The state behind the one screen of the app: two folders, and what is
//! currently being done with them. How it is drawn is in `layout`.

use std::{
	mem,
	path::{Path, PathBuf},
	sync::{
		Arc, Mutex,
		atomic::{AtomicBool, Ordering},
	},
	time::{Duration, Instant},
};

use gpui::{
	AppContext, Context, Entity, PathPromptOptions, PromptLevel, Subscription,
	Task, Window,
};

use super::{
	activity::Activity,
	remembered::Remembered,
	texts::{Folders, Language},
	update_center::UpdateCenter,
};
use crate::engine::{
	Change, Diff, Error, Mode, Progress, Side, SyncReport, Watch,
};

/// One of the two folders the user works with.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FolderSlot {
	pub path: Option<PathBuf>,
	/// False while the folder cannot be found, typically because its drive
	/// is not connected.
	pub reachable: bool,
	/// How many files the folder held at the last comparison, if any.
	pub files: Option<usize>,
}

impl FolderSlot {
	/// A folder chosen and found in this session.
	pub(super) fn chosen(path: PathBuf) -> Self {
		Self {
			path: Some(path),
			reachable: true,
			files: None,
		}
	}

	/// A folder from an earlier session, not looked for yet.
	pub(super) fn remembered(
		path: Option<PathBuf>,
		files: Option<usize>,
	) -> Self {
		Self {
			path,
			reachable: false,
			files,
		}
	}

	/// Takes in the result of looking for `folder`, unless another folder
	/// was chosen in the meantime.
	fn note(&mut self, (folder, found): (Option<PathBuf>, bool)) {
		if self.path == folder {
			self.reachable = found;
		}
	}

	pub fn is_ready(&self) -> bool {
		self.path.is_some() && self.reachable
	}

	/// True when a folder is chosen but its drive is not there.
	pub fn is_disconnected(&self) -> bool {
		self.path.is_some() && !self.reachable
	}
}

/// What the screen is showing below the two folders.
#[derive(Debug)]
pub enum Phase {
	Idle,
	Working(Job),
	Compared(Diff),
	Copied(SyncReport),
	Failed(Error),
}

/// Where the worker writes its progress and the screen reads it. The
/// worker may write as fast as it likes; the screen reads at its own pace,
/// so a flood of events costs nothing.
#[derive(Debug)]
struct Board {
	activity: Activity,
	/// When the current step began, for judging its pace.
	since: Instant,
}

impl Board {
	fn new(activity: Activity) -> Self {
		Self {
			activity,
			since: Instant::now(),
		}
	}

	/// Takes in one progress event; a new step starts the clock again.
	fn record(&mut self, progress: Progress) {
		let step = mem::discriminant(&self.activity);
		self.activity.record(progress);
		if mem::discriminant(&self.activity) != step {
			self.since = Instant::now();
		}
	}

	fn remaining(&self) -> Option<Duration> {
		self.activity.remaining(self.since.elapsed())
	}
}

/// Work running in the background.
#[derive(Debug)]
pub struct Job {
	cancel: Arc<AtomicBool>,
	board: Arc<Mutex<Board>>,
	/// Redraws the screen while the work runs; stops when dropped.
	_refresh: Task<()>,
}

impl Job {
	/// What the work last reported, and a guess at how long its current
	/// step still takes, if there is enough to go on.
	pub(super) fn latest(&self) -> (Activity, Option<Duration>) {
		let board = self.board.lock().unwrap();
		(board.activity.clone(), board.remaining())
	}

	/// Work that stands still at `activity`, as if its current step had
	/// begun `running` ago. Nothing runs behind it.
	#[cfg(any(test, feature = "preview"))]
	pub(super) fn frozen(activity: Activity, running: Duration) -> Self {
		Self {
			cancel: Arc::default(),
			board: Arc::new(Mutex::new(Board {
				activity,
				since: Instant::now() - running,
			})),
			_refresh: Task::ready(()),
		}
	}
}

pub struct Screen {
	/// The language everything on the screen is worded in.
	pub(super) language: &'static dyn Language,
	pub(super) source: FolderSlot,
	pub(super) target: FolderSlot,
	pub(super) phase: Phase,
	/// What the app knows about newer versions of itself.
	pub(super) updates: Entity<UpdateCenter>,
	remembered_file: Option<PathBuf>,
	_watch: Task<()>,
	_updates_seen: Subscription,
}

impl Screen {
	/// How often the two folders are looked for, so that connecting a drive
	/// is noticed without the user doing anything.
	const RECHECK: Duration = Duration::from_secs(2);
	/// How often running work refreshes the screen.
	const REFRESH: Duration = Duration::from_millis(100);

	/// Starts with the folders of the last session, if a file is given.
	pub(super) fn new(
		remembered_file: Option<PathBuf>,
		language: &'static dyn Language,
		updates: Entity<UpdateCenter>,
		cx: &mut Context<Self>,
	) -> Self {
		let remembered =
			remembered_file.as_deref().map(Remembered::load).unwrap_or_default();
		Self {
			language,
			source: FolderSlot::remembered(
				remembered.source,
				remembered.source_files,
			),
			target: FolderSlot::remembered(
				remembered.target,
				remembered.target_files,
			),
			phase: Phase::Idle,
			remembered_file,
			// Whatever changes about updates is shown right away.
			_updates_seen: cx.observe(&updates, |_, _, cx| cx.notify()),
			updates,
			_watch: Self::watch_folders(cx),
		}
	}

	/// Keeps `reachable` of both folders up to date.
	fn watch_folders(cx: &mut Context<Self>) -> Task<()> {
		cx.spawn(async move |this, cx| {
			loop {
				let Ok(folders) = this.read_with(cx, |this, _| {
					[this.source.path.clone(), this.target.path.clone()]
				}) else {
					break;
				};
				// Looking for a folder on a sleeping network drive can take a
				// while, so it happens off the main thread.
				let looked_for = cx
					.background_spawn(async move {
						folders.map(|folder| {
							let found = folder.as_deref().is_some_and(Path::is_dir);
							(folder, found)
						})
					})
					.await;
				let noted = this.update(cx, |this, cx| {
					let [source, target] = looked_for;
					this.source.note(source);
					this.target.note(target);
					cx.notify();
				});
				if noted.is_err() {
					break;
				}
				cx.background_executor().timer(Self::RECHECK).await;
			}
		})
	}

	pub(super) fn slot(&self, side: Side) -> &FolderSlot {
		match side {
			Side::Source => &self.source,
			Side::Target => &self.target,
		}
	}

	/// The two chosen folders, for naming paths relative to them.
	pub(super) fn folders(&self) -> Folders<'_> {
		Folders {
			source: self.source.path.as_deref(),
			target: self.target.path.as_deref(),
		}
	}

	pub(super) fn is_working(&self) -> bool {
		matches!(self.phase, Phase::Working(_))
	}

	/// Writes the two folders and their file counts to the remembered file.
	fn remember(&self) {
		let Some(file) = &self.remembered_file else {
			return;
		};
		let remembered = Remembered {
			source: self.source.path.clone(),
			target: self.target.path.clone(),
			source_files: self.source.files,
			target_files: self.target.files,
		};
		// Not being able to remember is no reason to interrupt the user.
		remembered.save(file).ok();
	}

	pub(super) fn can_compare(&self) -> bool {
		!self.is_working() && self.source.is_ready() && self.target.is_ready()
	}

	/// Opens the folder picker for one side.
	pub(super) fn choose_folder(&mut self, side: Side, cx: &mut Context<Self>) {
		if self.is_working() {
			return;
		}
		let picked = cx.prompt_for_paths(PathPromptOptions {
			files: false,
			directories: true,
			multiple: false,
			prompt: Some(self.language.choose_folder().into()),
		});
		cx.spawn(async move |this, cx| {
			let Ok(Ok(Some(folders))) = picked.await else {
				return;
			};
			let Some(folder) = folders.into_iter().next() else {
				return;
			};
			this.update(cx, |this, cx| this.set_folder(side, folder, cx)).ok();
		})
		.detach();
	}

	/// Takes a freshly chosen folder, remembers it, and starts over.
	fn set_folder(
		&mut self,
		side: Side,
		folder: PathBuf,
		cx: &mut Context<Self>,
	) {
		if self.is_working() {
			return;
		}
		let slot = match side {
			Side::Source => &mut self.source,
			Side::Target => &mut self.target,
		};
		*slot = FolderSlot::chosen(folder);
		self.phase = Phase::Idle;
		self.remember();
		cx.notify();
	}

	/// Compares the two folders in the background.
	pub(super) fn compare(&mut self, mode: Mode, cx: &mut Context<Self>) {
		if !self.can_compare() {
			return;
		}
		let (Some(source), Some(target)) =
			(self.source.path.clone(), self.target.path.clone())
		else {
			return;
		};
		// Knowing how many files there were last time is what lets this
		// comparison say how far along it is.
		let expected = self.source.files.zip(self.target.files);
		self.run(
			Activity::comparing(expected.map(|(ours, theirs)| ours + theirs)),
			move |watch| {
				Diff::between(&source, &target, mode, watch).map(Phase::Compared)
			},
			cx,
		);
	}

	/// Asks running work to stop at the next file or chunk.
	pub(super) fn cancel(&mut self) {
		if let Phase::Working(job) = &self.phase {
			job.cancel.store(true, Ordering::Relaxed);
		}
	}

	/// Takes one line of the comparison out of the copy, or puts it back.
	pub(super) fn toggle(&mut self, finding: usize, cx: &mut Context<Self>) {
		if let Phase::Compared(diff) = &mut self.phase
			&& let Some(finding) = diff.findings.get_mut(finding)
		{
			finding.selected = !finding.selected;
			cx.notify();
		}
	}

	/// Asks whether to copy what the comparison found, and copies on yes.
	pub(super) fn confirm_copy(
		&mut self,
		window: &mut Window,
		cx: &mut Context<Self>,
	) {
		let Phase::Compared(diff) = &self.phase else {
			return;
		};
		let files = diff.files_to_copy();
		if files == 0 || self.is_working() {
			return;
		}
		let replaced =
			diff.to_copy().filter(|file| file.change == Change::Different).count();
		let answer = window.prompt(
			PromptLevel::Info,
			&self.language.confirm_title(files),
			Some(&self.language.confirm_detail(&diff.source, &diff.target, replaced)),
			&[self.language.copy(), self.language.cancel()],
			cx,
		);
		cx.spawn(async move |this, cx| {
			if answer.await == Ok(0) {
				this.update(cx, |this, cx| this.copy(cx)).ok();
			}
		})
		.detach();
	}

	/// Copies what the comparison on screen found.
	fn copy(&mut self, cx: &mut Context<Self>) {
		match mem::replace(&mut self.phase, Phase::Idle) {
			Phase::Compared(diff) => self.run(
				Activity::copying(),
				move |watch| diff.sync(watch).map(Phase::Copied),
				cx,
			),
			// Something else happened while the question was open.
			other => self.phase = other,
		}
	}

	/// Runs engine work off the main thread and moves to the phase it ends
	/// in, to `Failed` with its error, or back to `Idle` when it was
	/// cancelled.
	fn run(
		&mut self,
		start: Activity,
		work: impl FnOnce(Watch) -> Result<Phase, Error> + Send + 'static,
		cx: &mut Context<Self>,
	) {
		let cancel = Arc::new(AtomicBool::new(false));
		let board = Arc::new(Mutex::new(Board::new(start)));

		let worker = cx.background_spawn({
			let (cancel, board) = (cancel.clone(), board.clone());
			async move {
				work(Watch::new(&cancel, &|progress| {
					board.lock().unwrap().record(progress)
				}))
			}
		});

		let refresh = cx.spawn(async move |this, cx| {
			loop {
				cx.background_executor().timer(Self::REFRESH).await;
				if this.update(cx, |_, cx| cx.notify()).is_err() {
					break;
				}
			}
		});

		cx.spawn(async move |this, cx| {
			let outcome = match worker.await {
				Ok(phase) => phase,
				Err(Error::Cancelled) => Phase::Idle,
				Err(error) => Phase::Failed(error),
			};
			this.update(cx, |this, cx| this.finish(outcome, cx)).ok();
		})
		.detach();

		// An update would cut this work off, so it has to wait.
		self.updates.update(cx, |updates, cx| updates.set_busy(true, cx));
		self.phase = Phase::Working(Job {
			cancel,
			board,
			_refresh: refresh,
		});
		cx.notify();
	}

	/// Ends the running work and shows its outcome. A finished comparison
	/// also tells how many files each folder holds, which is kept for the
	/// next one.
	fn finish(&mut self, outcome: Phase, cx: &mut Context<Self>) {
		self.updates.update(cx, |updates, cx| updates.set_busy(false, cx));
		if let Phase::Compared(diff) = &outcome {
			self.source.files = Some(diff.source_files);
			self.target.files = Some(diff.target_files);
			self.remember();
		}
		self.phase = outcome;
		cx.notify();
	}
}

#[cfg(feature = "preview")]
impl Screen {
	/// A screen held in one state, with nothing running behind it.
	pub(super) fn frozen(
		source: FolderSlot,
		target: FolderSlot,
		phase: Phase,
		language: &'static dyn Language,
		updates: Entity<UpdateCenter>,
		cx: &mut Context<Self>,
	) -> Self {
		Self {
			language,
			source,
			target,
			phase,
			remembered_file: None,
			_updates_seen: cx.observe(&updates, |_, _, cx| cx.notify()),
			updates,
			_watch: Task::ready(()),
		}
	}
}

#[cfg(test)]
mod tests {
	use std::fs;

	use gpui::{Entity, TestAppContext, VisualTestContext};

	use super::*;
	use crate::{
		engine::tests::Pair,
		ui::{
			tests::FakeUpdates,
			texts::{English, German},
		},
	};

	/// Two folders and the file that remembers them.
	struct Desk {
		pair: Pair,
		file: PathBuf,
	}

	impl Desk {
		fn new() -> Self {
			let pair = Pair::new();
			let file = pair.beside("config/folders.json");
			Self { pair, file }
		}

		/// As if both folders had been chosen in an earlier session.
		fn remembering(source: &Path, target: &Path) -> Self {
			let desk = Self::new();
			let remembered = Remembered {
				source: Some(source.to_owned()),
				target: Some(target.to_owned()),
				..Default::default()
			};
			remembered.save(&desk.file).unwrap();
			desk
		}

		fn remembering_both() -> Self {
			let desk = Self::new();
			let remembered = Remembered {
				source: Some(desk.pair.source.clone()),
				target: Some(desk.pair.target.clone()),
				..Default::default()
			};
			remembered.save(&desk.file).unwrap();
			desk
		}

		/// Opens the app window and lets it settle.
		fn open<'a>(
			&self,
			cx: &'a mut TestAppContext,
		) -> (Entity<Screen>, &'a mut VisualTestContext) {
			let file = self.file.clone();
			let (screen, cx) = cx.add_window_view(|_, cx| {
				let updates =
					cx.new(|cx| UpdateCenter::new(FakeUpdates::up_to_date(), cx));
				Screen::new(Some(file), &German, updates, cx)
			});
			cx.run_until_parked();
			(screen, cx)
		}
	}

	impl Screen {
		/// What the running work last reported.
		fn activity(&self) -> Activity {
			match &self.phase {
				Phase::Working(job) => job.latest().0,
				other => panic!("expected running work, got {other:?}"),
			}
		}

		fn diff(&self) -> &Diff {
			match &self.phase {
				Phase::Compared(diff) => diff,
				other => panic!("expected a comparison, found {other:?}"),
			}
		}
	}

	#[gpui::test]
	fn nothing_remembered_means_nothing_chosen(cx: &mut TestAppContext) {
		let desk = Desk::new();

		let (screen, cx) = desk.open(cx);

		screen.read_with(cx, |screen, _| {
			assert_eq!(screen.source, FolderSlot::default());
			assert_eq!(screen.target, FolderSlot::default());
			assert!(!screen.can_compare());
		});
	}

	#[gpui::test]
	fn remembered_folders_are_back_and_ready(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();

		let (screen, cx) = desk.open(cx);

		screen.read_with(cx, |screen, _| {
			assert_eq!(screen.source.path.as_ref(), Some(&desk.pair.source));
			assert_eq!(screen.target.path.as_ref(), Some(&desk.pair.target));
			assert!(screen.can_compare());
		});
	}

	#[gpui::test]
	fn a_remembered_folder_on_a_missing_drive_stays_but_blocks_comparing(
		cx: &mut TestAppContext,
	) {
		let pair = Pair::new();
		let unmounted = pair.beside("NAS/Fotos");
		let desk = Desk::remembering(&pair.source, &unmounted);

		let (screen, cx) = desk.open(cx);

		screen.read_with(cx, |screen, _| {
			assert_eq!(screen.target.path.as_ref(), Some(&unmounted));
			assert!(screen.target.is_disconnected());
			assert!(screen.source.is_ready());
			assert!(!screen.can_compare());
		});
	}

	#[gpui::test]
	fn comparing_becomes_possible_once_the_drive_appears(
		cx: &mut TestAppContext,
	) {
		let pair = Pair::new();
		let unmounted = pair.beside("NAS/Fotos");
		let desk = Desk::remembering(&pair.source, &unmounted);
		let (screen, cx) = desk.open(cx);

		fs::create_dir_all(&unmounted).unwrap();
		cx.executor().advance_clock(Screen::RECHECK);
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| assert!(screen.can_compare()));
	}

	#[gpui::test]
	fn a_drive_that_goes_away_blocks_comparing_again(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		let (screen, cx) = desk.open(cx);

		fs::remove_dir_all(&desk.pair.target).unwrap();
		cx.executor().advance_clock(Screen::RECHECK);
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| {
			assert!(screen.target.is_disconnected());
			assert!(!screen.can_compare());
		});
	}

	#[gpui::test]
	fn choosing_a_folder_fills_the_slot_and_remembers_it(
		cx: &mut TestAppContext,
	) {
		let desk = Desk::new();
		let (screen, cx) = desk.open(cx);

		screen.update(cx, |screen, cx| screen.choose_folder(Side::Target, cx));
		cx.simulate_path_prompt_response(|options| {
			assert!(options.directories && !options.files && !options.multiple);
			Some(vec![desk.pair.target.clone()])
		});
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| {
			assert_eq!(screen.target, FolderSlot::chosen(desk.pair.target.clone()));
			assert_eq!(screen.source, FolderSlot::default());
		});
		assert_eq!(
			Remembered::load(&desk.file),
			Remembered {
				target: Some(desk.pair.target.clone()),
				..Default::default()
			}
		);
	}

	#[gpui::test]
	fn closing_the_folder_picker_changes_nothing(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		let (screen, cx) = desk.open(cx);

		screen.update(cx, |screen, cx| screen.choose_folder(Side::Source, cx));
		cx.simulate_path_prompt_response(|_| None);
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| {
			assert_eq!(screen.source.path.as_ref(), Some(&desk.pair.source));
		});
	}

	#[gpui::test]
	fn comparing_shows_what_differs(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("2019/a.jpg", b"photo");
		desk.pair.in_both("b.jpg", b"same");
		let (screen, cx) = desk.open(cx);

		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| {
			assert_eq!(screen.diff().count(Change::MissingInTarget), 1);
			assert_eq!(screen.diff().identical, 1);
			assert!(!screen.is_working());
		});
	}

	#[gpui::test]
	fn comparing_remembers_how_many_files_each_folder_holds(
		cx: &mut TestAppContext,
	) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"1");
		desk.pair.in_source("b.jpg", b"1");
		desk.pair.in_target("a.jpg", b"1");
		let (screen, cx) = desk.open(cx);

		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		let remembered = Remembered::load(&desk.file);
		assert_eq!(remembered.source_files, Some(2));
		assert_eq!(remembered.target_files, Some(1));
	}

	#[gpui::test]
	fn the_next_comparison_expects_as_many_files_as_the_last_found(
		cx: &mut TestAppContext,
	) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"1");
		desk.pair.in_source("b.jpg", b"1");
		desk.pair.in_target("a.jpg", b"1");
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));

		screen.read_with(cx, |screen, _| {
			assert!(matches!(
				screen.activity(),
				Activity::Scanning {
					expected: Some(3),
					..
				}
			));
		});
	}

	#[gpui::test]
	fn a_first_comparison_has_nothing_to_go_on(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		let (screen, cx) = desk.open(cx);

		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));

		screen.read_with(cx, |screen, _| {
			assert!(matches!(
				screen.activity(),
				Activity::Scanning { expected: None, .. }
			));
		});
	}

	#[gpui::test]
	fn choosing_another_folder_forgets_how_many_files_the_old_one_held(
		cx: &mut TestAppContext,
	) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"1");
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.update(cx, |screen, cx| screen.choose_folder(Side::Source, cx));
		cx.simulate_path_prompt_response(|_| Some(vec![desk.pair.beside("x")]));
		cx.run_until_parked();

		let remembered = Remembered::load(&desk.file);
		assert_eq!(remembered.source_files, None);
		assert_eq!(remembered.target_files, Some(0));
	}

	#[gpui::test]
	fn work_is_shown_as_running_until_it_finishes(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		let (screen, cx) = desk.open(cx);

		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));

		screen.read_with(cx, |screen, _| {
			assert!(screen.is_working());
			assert!(!screen.can_compare(), "no second comparison on top");
		});
	}

	#[gpui::test]
	fn running_work_holds_updates_back(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"photo");
		let (screen, cx) = desk.open(cx);

		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		screen.read_with(cx, |screen, cx| {
			assert!(screen.updates.read(cx).is_busy());
		});
		cx.run_until_parked();

		screen.read_with(cx, |screen, cx| {
			assert!(!screen.updates.read(cx).is_busy());
		});
	}

	#[gpui::test]
	fn folders_cannot_be_changed_while_work_is_running(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		let (screen, cx) = desk.open(cx);

		screen.update(cx, |screen, cx| {
			screen.compare(Mode::Quick, cx);
			screen.choose_folder(Side::Source, cx);
		});

		assert!(!cx.did_prompt_for_paths());
	}

	#[gpui::test]
	fn choosing_another_folder_discards_the_old_result(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.update(cx, |screen, cx| screen.choose_folder(Side::Source, cx));
		cx.simulate_path_prompt_response(|_| Some(vec![desk.pair.beside("x")]));
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| {
			assert!(matches!(screen.phase, Phase::Idle));
		});
	}

	#[gpui::test]
	fn copying_asks_first_and_names_both_folders(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"photo");
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.update_in(cx, |screen, window, cx| screen.confirm_copy(window, cx));

		let (question, detail) = cx.pending_prompt().unwrap();
		assert_eq!(question, German.confirm_title(1));
		assert!(detail.contains(desk.pair.source.to_str().unwrap()));
		assert!(detail.contains(desk.pair.target.to_str().unwrap()));
		assert!(!desk.pair.target.join("a.jpg").exists(), "nothing copied yet");
	}

	#[gpui::test]
	fn the_screen_speaks_the_language_it_is_given(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"photo");
		let file = desk.file.clone();
		let (screen, cx) = cx.add_window_view(|_, cx| {
			let updates =
				cx.new(|cx| UpdateCenter::new(FakeUpdates::up_to_date(), cx));
			Screen::new(Some(file), &English, updates, cx)
		});
		cx.run_until_parked();
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.update_in(cx, |screen, window, cx| screen.confirm_copy(window, cx));

		let (question, detail) = cx.pending_prompt().unwrap();
		assert_eq!(question, "Copy 1 file to the target?");
		assert!(detail.starts_with("From: "), "{detail}");
		cx.simulate_prompt_answer("Copy");
		cx.run_until_parked();
		screen.read_with(cx, |screen, _| {
			assert!(matches!(screen.phase, Phase::Copied(_)));
		});
	}

	#[gpui::test]
	fn saying_yes_copies_and_reports(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"photo");
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.update_in(cx, |screen, window, cx| screen.confirm_copy(window, cx));
		cx.simulate_prompt_answer(German.copy());
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| {
			assert!(
				matches!(&screen.phase, Phase::Copied(report) if report.copied == 1)
			);
		});
		assert_eq!(fs::read(desk.pair.target.join("a.jpg")).unwrap(), b"photo");
	}

	#[gpui::test]
	fn saying_no_copies_nothing_and_keeps_the_result(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"photo");
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.update_in(cx, |screen, window, cx| screen.confirm_copy(window, cx));
		cx.simulate_prompt_answer(German.cancel());
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| {
			assert_eq!(screen.diff().to_copy().count(), 1);
		});
		assert!(!desk.pair.target.join("a.jpg").exists());
	}

	#[gpui::test]
	fn a_click_leaves_a_finding_out_and_another_puts_it_back(
		cx: &mut TestAppContext,
	) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"photo");
		desk.pair.in_source("b.jpg", b"photo");
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.update(cx, |screen, cx| screen.toggle(0, cx));
		screen.read_with(cx, |screen, _| {
			assert_eq!(screen.diff().files_to_copy(), 1);
		});

		screen.update(cx, |screen, cx| screen.toggle(0, cx));
		screen.read_with(cx, |screen, _| {
			assert_eq!(screen.diff().files_to_copy(), 2);
		});
	}

	#[gpui::test]
	fn only_what_is_selected_is_asked_about_and_copied(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"photo");
		desk.pair.in_source("b.jpg", b"new version");
		desk.pair.in_target("b.jpg", b"old");
		desk.pair.in_source("Mediathek/c.jpg", b"photo");
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		// The list reads: Mediathek/, a.jpg, then the different b.jpg.
		screen.update(cx, |screen, cx| {
			screen.toggle(0, cx);
			screen.toggle(2, cx);
		});
		screen.update_in(cx, |screen, window, cx| screen.confirm_copy(window, cx));

		let (question, detail) = cx.pending_prompt().unwrap();
		assert_eq!(question, German.confirm_title(1));
		assert_eq!(
			detail,
			German.confirm_detail(&desk.pair.source, &desk.pair.target, 0),
			"nothing that gets replaced is selected"
		);
		cx.simulate_prompt_answer(German.copy());
		cx.run_until_parked();
		assert_eq!(Pair::files(&desk.pair.target), ["a.jpg", "b.jpg"]);
		assert_eq!(fs::read(desk.pair.target.join("b.jpg")).unwrap(), b"old");
	}

	#[gpui::test]
	fn with_everything_left_out_there_is_no_question(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"photo");
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.update(cx, |screen, cx| screen.toggle(0, cx));
		screen.update_in(cx, |screen, window, cx| screen.confirm_copy(window, cx));

		assert!(!cx.has_pending_prompt());
	}

	#[gpui::test]
	fn a_new_comparison_selects_everything_again(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"photo");
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();
		screen.update(cx, |screen, cx| screen.toggle(0, cx));

		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| {
			assert_eq!(screen.diff().files_to_copy(), 1);
		});
	}

	#[gpui::test]
	fn nothing_to_copy_means_no_question(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_both("a.jpg", b"same");
		let (screen, cx) = desk.open(cx);
		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.update_in(cx, |screen, window, cx| screen.confirm_copy(window, cx));

		assert!(!cx.has_pending_prompt());
	}

	#[gpui::test]
	fn an_engine_error_reaches_the_screen_untranslated(cx: &mut TestAppContext) {
		let pair = Pair::new();
		let desk = Desk::remembering(&pair.source, &pair.source);
		let (screen, cx) = desk.open(cx);

		screen.update(cx, |screen, cx| screen.compare(Mode::Quick, cx));
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| {
			assert!(matches!(screen.phase, Phase::Failed(Error::SameFolder)));
			assert!(!screen.is_working());
		});
	}

	#[gpui::test]
	fn cancelling_returns_to_the_start(cx: &mut TestAppContext) {
		let desk = Desk::remembering_both();
		desk.pair.in_source("a.jpg", b"photo");
		let (screen, cx) = desk.open(cx);

		screen.update(cx, |screen, cx| {
			screen.compare(Mode::Thorough, cx);
			screen.cancel();
		});
		cx.run_until_parked();

		screen.read_with(cx, |screen, _| {
			assert!(matches!(screen.phase, Phase::Idle));
			assert!(screen.can_compare());
		});
	}
}
