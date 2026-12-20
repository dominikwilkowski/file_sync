//! Renders the screen in each of its states to PNG files, without showing a
//! window. A development aid: it is how the look of the app is checked, and
//! where screenshots come from. Only built with the `preview` feature.

use std::{
	error::Error as StdError,
	fs, io,
	path::{Path, PathBuf},
	time::Duration,
};

use gpui::{
	AppContext, Context, Entity, Pixels, Render, Size, VisualTestAppContext, px,
	size,
};

use super::{
	about::About,
	activity::{Activity, Scanned},
	screen::{FolderSlot, Job, Phase, Screen},
	texts::{Language, Locale},
	theme::Theme,
	update_center::{UpdateCenter, UpdateState},
};
use crate::{
	engine::{Change, Diff, DiffEntry, Error, Finding, SyncReport, Transfer},
	update::{Error as UpdateError, Version},
};

/// A state of the update centre worth looking at.
#[derive(Debug, Clone, Copy)]
enum Updates {
	Quiet,
	Checking,
	UpToDate,
	CheckFailed,
	Offered,
	OfferedWhileBusy,
	OfferedByDownload,
	Installing,
	InstallFailed,
}

impl Updates {
	const ALL: [Self; 9] = [
		Self::Quiet,
		Self::Checking,
		Self::UpToDate,
		Self::CheckFailed,
		Self::Offered,
		Self::OfferedWhileBusy,
		Self::OfferedByDownload,
		Self::Installing,
		Self::InstallFailed,
	];

	fn center(self) -> UpdateCenter {
		let release = Version::parse("1.2.0").expect("a plain version");
		let offline = || UpdateError::Unreachable;
		let (state, installable, busy) = match self {
			Self::Quiet => (UpdateState::Quiet, true, false),
			Self::Checking => (UpdateState::Checking, true, false),
			Self::UpToDate => (UpdateState::UpToDate, true, false),
			Self::CheckFailed => (UpdateState::CheckFailed(offline()), true, false),
			Self::Offered => (UpdateState::Available(release), true, false),
			Self::OfferedWhileBusy => (UpdateState::Available(release), true, true),
			Self::OfferedByDownload => {
				(UpdateState::Available(release), false, false)
			},
			Self::Installing => (UpdateState::Installing(release), true, false),
			Self::InstallFailed => {
				(UpdateState::InstallFailed(release, offline()), true, false)
			},
		};
		UpdateCenter::frozen(state, installable, busy)
	}
}

/// One state of the screen worth looking at.
#[derive(Debug, Clone, Copy)]
enum Scene {
	NothingChosen,
	DriveMissing,
	Ready,
	ScanningFirstTime,
	Scanning,
	Verifying,
	Copying,
	Differences,
	SomeLeftOut,
	AllLeftOut,
	Identical,
	NothingMissing,
	Copied,
	CopiedWithFailures,
	Failed,
}

impl Scene {
	const ALL: [Self; 15] = [
		Self::NothingChosen,
		Self::DriveMissing,
		Self::Ready,
		Self::ScanningFirstTime,
		Self::Scanning,
		Self::Verifying,
		Self::Copying,
		Self::Differences,
		Self::SomeLeftOut,
		Self::AllLeftOut,
		Self::Identical,
		Self::NothingMissing,
		Self::Copied,
		Self::CopiedWithFailures,
		Self::Failed,
	];

	const SOURCE: &str = "/Users/eltern/Bilder/Fotos";
	const TARGET: &str = "/Volumes/NAS/Sicherung/Fotos";

	fn screen(
		self,
		language: &'static dyn Language,
		updates: Entity<UpdateCenter>,
		cx: &mut Context<Screen>,
	) -> Screen {
		let chosen = |folder: &str| FolderSlot::chosen(folder.into());
		let (source, target) = match self {
			Self::NothingChosen => Default::default(),
			Self::DriveMissing => (
				chosen(Self::SOURCE),
				FolderSlot::remembered(Some(Self::TARGET.into()), None),
			),
			_ => (chosen(Self::SOURCE), chosen(Self::TARGET)),
		};
		Screen::frozen(source, target, self.phase(), language, updates, cx)
	}

	fn phase(self) -> Phase {
		// Work in progress looks as if its step had begun so many seconds ago.
		let working = |activity, seconds| {
			Phase::Working(Job::frozen(activity, Duration::from_secs(seconds)))
		};
		match self {
			Self::NothingChosen | Self::DriveMissing | Self::Ready => Phase::Idle,
			Self::ScanningFirstTime => working(Self::scanning(None), 0),
			Self::Scanning => working(Self::scanning(Some(537_464)), 95),
			Self::Verifying => working(
				Activity::Verifying(Transfer {
					done: 1_204,
					total: 12_470,
					bytes_done: 96_000_000_000,
					bytes_total: 1_300_000_000_000,
					folder: "2019/Urlaub Müller".into(),
				}),
				16 * 60,
			),
			Self::Copying => working(
				Activity::Copying(Transfer {
					done: 12,
					total: 39,
					bytes_done: 410_000_000,
					bytes_total: 1_300_000_000,
					folder: "2021/Oma".into(),
				}),
				40,
			),
			Self::Differences => {
				let mut diff = Self::diff(506_776, 2, 5);
				diff.problems.push(Self::unreadable("2016/Privat"));
				diff.problems.push(Self::unreadable("2016/Steuer"));
				Phase::Compared(diff)
			},
			Self::SomeLeftOut => {
				let mut diff = Self::diff(506_776, 2, 5);
				for left_out in [0, 3, 5] {
					diff.findings[left_out].selected = false;
				}
				Phase::Compared(diff)
			},
			Self::AllLeftOut => {
				let mut diff = Self::diff(34, 0, 5);
				for finding in &mut diff.findings {
					finding.selected = false;
				}
				Phase::Compared(diff)
			},
			Self::Identical => Phase::Compared(Self::diff(0, 0, 0)),
			Self::NothingMissing => Phase::Compared(Self::diff(0, 0, 5)),
			Self::Copied => Phase::Copied(SyncReport {
				copied: 39,
				bytes: 1_300_000_000,
				failed: Vec::new(),
			}),
			Self::CopiedWithFailures => Phase::Copied(SyncReport {
				copied: 33,
				bytes: 1_100_000_000,
				failed: (0..6)
					.map(|photo| {
						Self::unreadable(&format!("2021/Oma/IMG_044{photo}.jpg"))
					})
					.collect(),
			}),
			Self::Failed => Phase::Failed(Error::FolderUnavailable {
				path: Self::TARGET.into(),
			}),
		}
	}

	/// A scan part of the way through. `expected` is what an earlier
	/// comparison counted, if there was one.
	fn scanning(expected: Option<usize>) -> Activity {
		Activity::Scanning {
			source: Scanned {
				files: 148_412,
				folder: "2019/Urlaub Müller".into(),
			},
			target: Scanned {
				files: 24_019,
				folder: "2017/Ostern".into(),
			},
			expected,
		}
	}

	/// A comparison with the given number of files in each group. Most of
	/// what is missing lies in two folders the target lacks entirely.
	fn diff(missing: usize, different: usize, only_in_target: usize) -> Diff {
		let finding =
			|path: &str, change, whole_folder, files: usize, size| Finding {
				path: path.into(),
				change,
				whole_folder,
				size,
				files: (0..files)
					.map(|photo| DiffEntry {
						path: format!("{photo}.jpg"),
						change,
						size: size / files as u64,
						source_file: PathBuf::from(Self::SOURCE),
						target_file: PathBuf::from(Self::TARGET),
					})
					.collect(),
				selected: true,
			};

		let single = missing.min(3);
		let small = (missing - single).min(31);
		let large = missing - single - small;
		let mut findings = Vec::new();
		if large > 0 {
			findings.push(finding(
				"2018/Hochzeit Anna und Tom/Vom Fotografen/Bearbeitet in voller \
				 Auflösung/Standesamt und Empfang",
				Change::MissingInTarget,
				true,
				large,
				large as u64 * 250_000,
			));
		}
		if small > 0 {
			findings.push(finding(
				"2019/Urlaub Müller",
				Change::MissingInTarget,
				true,
				small,
				small as u64 * 2_900_000,
			));
		}
		for photo in 0..single {
			findings.push(finding(
				&format!("2021/Oma/IMG_{:04}.jpg", 440 + photo),
				Change::MissingInTarget,
				false,
				1,
				2_900_000 + photo as u64 * 173_000,
			));
		}
		for photo in 0..different {
			findings.push(finding(
				&format!("2021/Garten/IMG_{:04}.jpg", 12 + photo),
				Change::Different,
				false,
				1,
				5_100_000,
			));
		}
		if only_in_target > 0 {
			findings.push(finding(
				"alt/Scans",
				Change::OnlyInTarget,
				true,
				only_in_target,
				only_in_target as u64 * 1_000_000,
			));
		}

		Diff {
			source: Self::SOURCE.into(),
			target: Self::TARGET.into(),
			findings,
			identical: 30_688,
			source_files: 30_688 + missing + different,
			target_files: 30_688 + different + only_in_target,
			..Diff::default()
		}
	}

	fn unreadable(relative: &str) -> Error {
		Error::Read {
			path: PathBuf::from(Self::SOURCE).join(relative),
			source: io::ErrorKind::PermissionDenied.into(),
		}
	}
}

pub struct Preview;

impl Preview {
	/// How far into its animations each scene is captured.
	const MOMENT: Duration = Duration::from_millis(700);

	/// The main screen with an update note on it, in the states where the
	/// note matters.
	const WITH_UPDATES: [(Scene, Updates); 5] = [
		(Scene::Differences, Updates::Offered),
		(Scene::Copying, Updates::OfferedWhileBusy),
		(Scene::Ready, Updates::OfferedByDownload),
		(Scene::Ready, Updates::Installing),
		(Scene::Ready, Updates::InstallFailed),
	];

	/// Renders the main screen and the About window into `folder`, in every
	/// state and every language, and returns the files written. The main
	/// screen is rendered at the size the window opens with and at the
	/// smallest it can be.
	pub fn render_all(folder: &Path) -> Result<Vec<PathBuf>, Box<dyn StdError>> {
		fs::create_dir_all(folder)?;
		let mut cx =
			VisualTestAppContext::new(gpui_platform::current_platform(false));
		let sizes = [("", Theme::WINDOW), ("-small", Theme::WINDOW_MIN)];
		let quiet = Scene::ALL.map(|scene| (scene, Updates::Quiet));
		let screens = quiet.into_iter().chain(Self::WITH_UPDATES);
		let mut files = Vec::new();

		for (number, (scene, updates)) in screens.enumerate() {
			for language in Locale::LANGUAGES {
				for (suffix, (width, height)) in sizes {
					let name = match updates {
						Updates::Quiet => format!("{:02}-{scene:?}", number + 1),
						_ => format!("{:02}-{scene:?}-Update{updates:?}", number + 1),
					};
					let file =
						folder.join(format!("{name}-{}{suffix}.png", language.code()));
					Self::shoot(&mut cx, size(px(width), px(height)), &file, |cx| {
						let updates = cx.new(|_| updates.center());
						scene.screen(language, updates, cx)
					})?;
					files.push(file);
				}
			}
		}

		let (width, height) = About::SIZE;
		for updates in Updates::ALL {
			for language in Locale::LANGUAGES {
				let file =
					folder.join(format!("About-{updates:?}-{}.png", language.code()));
				Self::shoot(&mut cx, size(px(width), px(height)), &file, |cx| {
					let updates = cx.new(|_| updates.center());
					About::new(language, updates, cx)
				})?;
				files.push(file);
			}
		}
		Ok(files)
	}

	/// Opens a window that nobody sees, lets `build` fill it, and saves
	/// what it shows.
	fn shoot<V: Render + 'static>(
		cx: &mut VisualTestAppContext,
		size: Size<Pixels>,
		file: &Path,
		build: impl FnOnce(&mut Context<V>) -> V,
	) -> Result<(), Box<dyn StdError>> {
		let window = cx.open_offscreen_window(size, |window, cx| {
			window.set_rem_size(px(Theme::FONT_SIZE));
			cx.new(build)
		})?;
		cx.run_until_parked();
		cx.advance_clock(Self::MOMENT);

		let image = cx.update_window(window.into(), |_, window, cx| {
			window.draw(cx).clear(cx);
			window.render_to_image()
		})??;
		image.save(file)?;
		cx.update_window(window.into(), |_, window, _| window.remove_window())?;
		Ok(())
	}
}
