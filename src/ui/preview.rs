//! Renders the screen in each of its states to PNG files, without showing a
//! window. A development aid: it is how the look of the app is checked, and
//! where screenshots come from. Only built with the `preview` feature.

use std::{
	error::Error as StdError,
	fs, io,
	path::{Path, PathBuf},
	time::Duration,
};

use gpui::{AppContext, VisualTestAppContext, px, size};

use super::{
	activity::{Activity, Scanned, Transfer},
	screen::{FolderSlot, Phase, Screen},
	texts::{Language, Locale},
	theme::Theme,
};
use crate::engine::{
	Change, Diff, DiffEntry, Error, Extent, Finding, SyncReport,
};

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
	Identical,
	NothingMissing,
	Copied,
	CopiedWithFailures,
	Failed,
}

impl Scene {
	const ALL: [Self; 13] = [
		Self::NothingChosen,
		Self::DriveMissing,
		Self::Ready,
		Self::ScanningFirstTime,
		Self::Scanning,
		Self::Verifying,
		Self::Copying,
		Self::Differences,
		Self::Identical,
		Self::NothingMissing,
		Self::Copied,
		Self::CopiedWithFailures,
		Self::Failed,
	];

	const SOURCE: &str = "/Users/eltern/Bilder/Fotos";
	const TARGET: &str = "/Volumes/NAS/Sicherung/Fotos";

	fn screen(self, language: &'static dyn Language) -> Screen {
		let source = FolderSlot::chosen(Self::SOURCE.into());
		let target = FolderSlot::chosen(Self::TARGET.into());
		let unhurried = Duration::ZERO;
		let (source, target, phase, running) = match self {
			Self::NothingChosen => {
				(FolderSlot::default(), FolderSlot::default(), Phase::Idle, unhurried)
			},
			Self::DriveMissing => (
				source,
				FolderSlot::remembered(Some(Self::TARGET.into()), None),
				Phase::Idle,
				unhurried,
			),
			Self::Ready => (source, target, Phase::Idle, unhurried),
			Self::ScanningFirstTime => {
				let scanning = Self::scanning(None);
				(source, target, Phase::Working(scanning), unhurried)
			},
			Self::Scanning => {
				let scanning = Self::scanning(Some(537_464));
				let running = Duration::from_secs(95);
				(source, target, Phase::Working(scanning), running)
			},
			Self::Verifying => {
				let verifying = Activity::Verifying(Transfer {
					done: 1_204,
					total: 12_470,
					bytes_done: 96_000_000_000,
					bytes_total: 1_300_000_000_000,
					folder: "2019/Urlaub Müller".into(),
				});
				let running = Duration::from_secs(16 * 60);
				(source, target, Phase::Working(verifying), running)
			},
			Self::Copying => {
				let copying = Activity::Copying(Transfer {
					done: 12,
					total: 39,
					bytes_done: 410_000_000,
					bytes_total: 1_300_000_000,
					folder: "2021/Oma".into(),
				});
				let running = Duration::from_secs(40);
				(source, target, Phase::Working(copying), running)
			},
			Self::Differences => {
				let mut diff = Self::diff(506_776, 2, 5);
				diff.problems.push(Self::unreadable("2016/Privat"));
				diff.problems.push(Self::unreadable("2016/Steuer"));
				(source, target, Phase::Compared(diff), unhurried)
			},
			Self::Identical => {
				let diff = Self::diff(0, 0, 0);
				(source, target, Phase::Compared(diff), unhurried)
			},
			Self::NothingMissing => {
				let diff = Self::diff(0, 0, 5);
				(source, target, Phase::Compared(diff), unhurried)
			},
			Self::Copied => {
				let report = SyncReport {
					copied: 39,
					bytes: 1_300_000_000,
					failed: Vec::new(),
				};
				(source, target, Phase::Copied(report), unhurried)
			},
			Self::CopiedWithFailures => {
				let report = SyncReport {
					copied: 33,
					bytes: 1_100_000_000,
					failed: (0..6)
						.map(|photo| {
							Self::unreadable(&format!("2021/Oma/IMG_044{photo}.jpg"))
						})
						.collect(),
				};
				(source, target, Phase::Copied(report), unhurried)
			},
			Self::Failed => {
				let gone = Error::FolderUnavailable {
					path: Self::TARGET.into(),
				};
				(source, target, Phase::Failed(gone), unhurried)
			},
		};
		Screen::frozen(source, target, phase, running, language)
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
		let files = |change, count: usize| {
			(0..count).map(move |photo| DiffEntry {
				path: format!("{photo}.jpg"),
				change,
				size: 250_000,
				source_file: PathBuf::from(Self::SOURCE),
				target_file: PathBuf::from(Self::TARGET),
			})
		};
		let finding = |path: &str, change, extent, size| Finding {
			path: path.into(),
			change,
			extent,
			size,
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
				Extent::Folder { files: large },
				large as u64 * 250_000,
			));
		}
		if small > 0 {
			findings.push(finding(
				"2019/Urlaub Müller",
				Change::MissingInTarget,
				Extent::Folder { files: small },
				small as u64 * 2_900_000,
			));
		}
		for photo in 0..single {
			findings.push(finding(
				&format!("2021/Oma/IMG_{:04}.jpg", 440 + photo),
				Change::MissingInTarget,
				Extent::File,
				2_900_000 + photo as u64 * 173_000,
			));
		}
		for photo in 0..different {
			findings.push(finding(
				&format!("2021/Garten/IMG_{:04}.jpg", 12 + photo),
				Change::Different,
				Extent::File,
				5_100_000,
			));
		}
		if only_in_target > 0 {
			findings.push(finding(
				"alt/Scans",
				Change::OnlyInTarget,
				Extent::Folder {
					files: only_in_target,
				},
				only_in_target as u64 * 1_000_000,
			));
		}

		Diff {
			source: Self::SOURCE.into(),
			target: Self::TARGET.into(),
			entries: files(Change::MissingInTarget, missing)
				.chain(files(Change::Different, different))
				.chain(files(Change::OnlyInTarget, only_in_target))
				.collect(),
			findings,
			identical: 30_688,
			source_files: 30_688 + missing + different,
			target_files: 30_688 + different + only_in_target,
			problems: Vec::new(),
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

	/// Renders every scene into `folder` in every language, once at the size
	/// the window opens with and once at the smallest it can be, and returns
	/// the files written.
	pub fn render_all(folder: &Path) -> Result<Vec<PathBuf>, Box<dyn StdError>> {
		fs::create_dir_all(folder)?;
		let mut cx =
			VisualTestAppContext::new(gpui_platform::current_platform(false));
		let sizes = [("", Theme::WINDOW), ("-small", Theme::WINDOW_MIN)];
		let mut files = Vec::new();

		for (number, scene) in Scene::ALL.into_iter().enumerate() {
			for language in Locale::LANGUAGES {
				for (suffix, (width, height)) in sizes {
					let window = cx.open_offscreen_window(
						size(px(width), px(height)),
						|window, cx| {
							window.set_rem_size(px(Theme::FONT_SIZE));
							cx.new(|_| scene.screen(language))
						},
					)?;
					cx.run_until_parked();
					cx.advance_clock(Self::MOMENT);

					let image = cx.update_window(window.into(), |_, window, cx| {
						window.draw(cx).clear(cx);
						window.render_to_image()
					})??;
					let name = format!(
						"{:02}-{scene:?}-{}{suffix}.png",
						number + 1,
						language.code()
					);
					let file = folder.join(name);
					image.save(&file)?;
					files.push(file);

					cx.update_window(window.into(), |_, window, _| {
						window.remove_window()
					})?;
				}
			}
		}
		Ok(files)
	}
}
