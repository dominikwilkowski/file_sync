//! How the screen is drawn. What it shows is decided in `screen`.

use std::{ops::Range, time::Duration};

use gpui::{
	Animation, AnimationExt, AnyElement, App, Context, Div, FontWeight,
	IntoElement, Render, RenderOnce, SharedString, Window, div, prelude::*,
	pulsating_between, rems, rgb, uniform_list,
};

use super::{
	activity::Activity,
	motion::{Connector, Motion},
	screen::{Job, Phase, Screen},
	status::Status,
	texts::{Language, Remaining},
	theme::Theme,
	update_offer::UpdateOffer,
	widgets::{Badge, Button, Checkbox, ClickHandler, Hint, ProgressBar, Stat},
};
use crate::engine::{Diff, Error, Finding, Mode, Side, SyncReport};

impl Phase {
	/// What the lane between the two folders shows.
	pub(super) fn motion(&self) -> Motion {
		match self {
			Self::Working(job) => match job.latest() {
				(Activity::Copying(_), _) => Motion::Copying,
				_ => Motion::Comparing,
			},
			Self::Compared(diff) if diff.findings.is_empty() => Motion::Done,
			Self::Copied(report) if report.failed.is_empty() => Motion::Done,
			_ => Motion::Still,
		}
	}
}

impl Screen {
	/// How many failed files are spelled out before the rest is summed up.
	const FAILURES_SHOWN: usize = 4;
	/// Width of the column beside the list of differences, in font sizes.
	const SUMMARY_WIDTH: f32 = 17.0;
	/// How far the update note floats above the bottom edge, in font sizes.
	const NOTE_LIFT: f32 = 5.2;

	/// The note in the corner that a newer version exists. It floats above
	/// the screen and waits there; nothing happens until its button is
	/// pressed.
	fn update_note(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
		UpdateOffer::has_something(self.updates.read(cx)).then(|| {
			Theme::panel()
				.absolute()
				// Above the row of buttons, so that it covers none of them.
				.bottom(rems(Self::NOTE_LIFT))
				.right(rems(1.0))
				.w(rems(Self::SUMMARY_WIDTH))
				.p_4()
				.shadow_lg()
				// Clicks on the note do not reach what lies beneath it.
				.occlude()
				.child(
					UpdateOffer::new(self.language, self.updates.clone()).postponable(),
				)
		})
	}

	fn folder_cards(&self, cx: &mut Context<Self>) -> impl IntoElement {
		div()
			.flex()
			.items_stretch()
			.gap_2()
			.child(self.folder_card(Side::Source, cx))
			.child(
				div().flex().items_center().child(Connector::new(self.phase.motion())),
			)
			.child(self.folder_card(Side::Target, cx))
	}

	fn folder_card(&self, side: Side, cx: &mut Context<Self>) -> AnyElement {
		let slot = self.slot(side);
		let color = Theme::side(side);
		let (button, pulse) = match side {
			Side::Source => ("choose-source", "pulse-source"),
			Side::Target => ("choose-target", "pulse-target"),
		};
		let choose = if slot.path.is_some() {
			self.language.change_folder()
		} else {
			self.language.choose_folder()
		};

		let heading = div()
			.flex()
			.items_baseline()
			.gap_3()
			.child(
				div()
					.text_xl()
					.font_weight(FontWeight::BOLD)
					.text_color(rgb(color))
					.child(self.language.side(side)),
			)
			.child(
				div().text_color(rgb(Theme::MUTED)).child(self.language.role(side)),
			);

		let name = match &slot.path {
			None => {
				div().text_color(rgb(Theme::MUTED)).child(self.language.no_folder())
			},
			Some(path) => {
				let name = path.file_name().unwrap_or(path.as_os_str());
				div()
					.text_2xl()
					.font_weight(FontWeight::SEMIBOLD)
					.child(name.to_string_lossy().into_owned())
			},
		};
		let location = slot.path.as_ref().map(|path| {
			div()
				.text_sm()
				.text_color(rgb(Theme::MUTED))
				.overflow_hidden()
				.whitespace_nowrap()
				.text_ellipsis_start()
				.child(path.to_string_lossy().into_owned())
		});

		let folder = div()
			.flex()
			.items_center()
			.justify_between()
			.gap_3()
			.child(
				div()
					.flex_1()
					.min_w_0()
					.flex()
					.flex_col()
					.when(slot.is_disconnected(), |folder| folder.opacity(0.4))
					.child(name.truncate())
					.children(location),
			)
			.child(
				Button::new(button, choose)
					.compact(true)
					.enabled(!self.is_working())
					.on_click(
						cx.listener(move |this, _, _, cx| this.choose_folder(side, cx)),
					),
			);

		let card = Theme::panel()
			.flex_1()
			.min_w_0()
			.flex()
			.flex_col()
			.gap_1()
			.px_5()
			.py_3()
			.border_2()
			.child(heading)
			.child(folder)
			.when(slot.is_disconnected(), |card| {
				card.child(
					div()
						.font_weight(FontWeight::SEMIBOLD)
						.text_color(rgb(Theme::DANGER))
						.child(self.language.not_connected()),
				)
			});

		if self.is_working() {
			// The folder in use breathes in its own colour.
			card
				.with_animation(
					pulse,
					Animation::new(Duration::from_secs(2))
						.repeat()
						.with_easing(pulsating_between(0.25, 1.0)),
					move |card, strength| card.border_color(Theme::tint(color, strength)),
				)
				.into_any_element()
		} else {
			card.into_any_element()
		}
	}

	fn body(&self, cx: &mut Context<Self>) -> AnyElement {
		match &self.phase {
			Phase::Idle => self.compare_buttons(cx).into_any_element(),
			Phase::Working(job) => self.working(job, cx),
			Phase::Compared(diff) => self.comparison(diff, cx),
			Phase::Copied(report) => self.report(report, cx),
			Phase::Failed(error) => self.failure(error, cx),
		}
	}

	/// The two ways to compare, and a line on what is needed or what they do.
	fn compare_buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
		// Beside the copy button they step back; anywhere else they lead.
		let primary = !matches!(self.phase, Phase::Compared(_));
		let ready = self.can_compare();
		let idle = matches!(self.phase, Phase::Idle);
		let label = if idle {
			self.language.compare()
		} else {
			self.language.compare_again()
		};
		let hint = if self.source.is_disconnected() || self.target.is_disconnected()
		{
			Some(self.language.hint_connect())
		} else if !ready {
			Some(self.language.hint_choose_both())
		} else if idle {
			Some(self.language.hint_modes())
		} else {
			None
		};

		div()
			.flex()
			.flex_col()
			.gap_3()
			.child(
				div()
					.flex()
					.items_center()
					.gap_3()
					.child(
						Button::new("compare", label)
							.primary(primary)
							.compact(!primary)
							.enabled(ready)
							.on_click(
								cx.listener(|this, _, _, cx| this.compare(Mode::Quick, cx)),
							),
					)
					.child(
						Button::new(
							"compare-thoroughly",
							self.language.compare_thoroughly(),
						)
						.compact(!primary)
						.enabled(ready)
						.on_click(
							cx.listener(|this, _, _, cx| this.compare(Mode::Thorough, cx)),
						),
					),
			)
			.when_some(hint, |buttons, hint| {
				buttons.child(
					div().max_w(rems(42.)).text_color(rgb(Theme::MUTED)).child(hint),
				)
			})
	}

	/// Progress of running work, and the way out of it.
	fn working(&self, job: &Job, cx: &mut Context<Self>) -> AnyElement {
		let (activity, remaining) = job.latest();
		let mut details = activity.details(self.language).into_iter();
		let numbers = details.next();
		let remaining =
			remaining.map(|time| self.language.remaining(Remaining::of(time)));

		Theme::panel()
			.flex()
			.flex_col()
			.gap_4()
			.p_6()
			.child(
				div()
					.text_2xl()
					.font_weight(FontWeight::SEMIBOLD)
					.child(activity.headline(self.language)),
			)
			.child(ProgressBar::new(activity.fraction()))
			.child(
				div()
					.flex()
					.flex_col()
					.gap_1()
					.child(
						div()
							.flex()
							.justify_between()
							.gap_4()
							.children(numbers.map(|numbers| div().child(numbers)))
							.children(remaining.map(|remaining| {
								div()
									.flex_none()
									.font_weight(FontWeight::SEMIBOLD)
									.text_color(rgb(Theme::READ))
									.child(remaining)
							})),
					)
					.children(details.map(|folder| {
						div()
							.text_color(rgb(Theme::MUTED))
							.overflow_hidden()
							.whitespace_nowrap()
							.text_ellipsis_start()
							.child(folder)
					})),
			)
			.child(
				div().flex().child(
					Button::new("cancel", self.language.cancel())
						.on_click(cx.listener(|this, _, _, _| this.cancel())),
				),
			)
			.into_any_element()
	}

	/// What a comparison found, and the button to act on it. The list gets
	/// the full height; the numbers and any warnings stand beside it.
	fn comparison(&self, diff: &Diff, cx: &mut Context<Self>) -> AnyElement {
		let findings = if diff.findings.is_empty() {
			Self::verdict(
				self.language.all_identical(),
				self.language.all_identical_detail(),
			)
		} else {
			self.differences(diff.findings.len(), cx)
		};

		let actions = if diff.offers_copies() {
			// Everything may have been left out; the button then stays put.
			let files = diff.files_to_copy();
			let label = match files {
				0 => self.language.nothing_selected().to_owned(),
				_ => self.language.copy_button(files, diff.bytes_to_copy()),
			};
			div()
				.flex()
				.flex_wrap()
				.items_center()
				.gap_3()
				.child(
					Button::new("copy", label).primary(true).enabled(files > 0).on_click(
						cx.listener(|this, _, window, cx| this.confirm_copy(window, cx)),
					),
				)
				.child(self.compare_buttons(cx))
				.into_any_element()
		} else {
			self.compare_buttons(cx).into_any_element()
		};

		div()
			.flex_1()
			.min_h_0()
			.flex()
			.flex_col()
			.gap_3()
			.child(
				div()
					.flex_1()
					.min_h_0()
					.flex()
					.gap_3()
					.child(findings)
					.child(self.summary(diff)),
			)
			.child(actions)
			.into_any_element()
	}

	/// The column beside the list: how many files have which status, which
	/// doubles as the key to the signs in the list, and what went wrong.
	fn summary(&self, diff: &Diff) -> impl IntoElement {
		let stats = Status::ALL.into_iter().enumerate().map(|(index, status)| {
			Stat::new(
				Badge::new(
					("stat", index),
					Theme::icon(status),
					Theme::status(status),
					self.language.status(status),
				),
				self.language.count(status.count(diff)),
				self.language.group(status),
			)
		});
		let nothing_to_copy = !diff.offers_copies() && !diff.findings.is_empty();

		Theme::panel()
			.id("summary")
			.flex_none()
			.w(rems(Self::SUMMARY_WIDTH))
			.overflow_y_scroll()
			.flex()
			.flex_col()
			.gap_2()
			.p_4()
			.children(stats)
			.when(nothing_to_copy, |summary| {
				summary.child(Self::note(
					Theme::SUCCESS,
					self.language.nothing_missing(),
					[self.language.nothing_missing_detail().to_owned()],
				))
			})
			.children(self.problems(
				&diff.problems,
				self.language.unreadable(diff.problems.len()),
				1,
			))
	}

	/// The scrolling list of everything that differs. A click on a line
	/// that would be copied leaves it out, or takes it back in.
	fn differences(&self, rows: usize, cx: &mut Context<Self>) -> AnyElement {
		let list = uniform_list(
			"differences",
			rows,
			cx.processor(|this, range: Range<usize>, _, cx| {
				let Phase::Compared(diff) = &this.phase else {
					return Vec::new();
				};
				let visible = diff.findings.get(range.clone()).unwrap_or_default();
				let language = this.language;
				range
					.zip(visible)
					.map(|(index, finding)| {
						let toggle =
							cx.listener(move |this, _, _, cx| this.toggle(index, cx));
						FindingRow::new(index, finding, language, Box::new(toggle))
					})
					.collect()
			}),
		);
		Theme::panel()
			.flex_1()
			.min_w_0()
			.min_h_0()
			.overflow_hidden()
			.py_1()
			.child(list.size_full())
			.into_any_element()
	}

	/// A large, centred good-news message that fills the free space.
	fn verdict(headline: &'static str, detail: &'static str) -> AnyElement {
		Theme::panel()
			.flex_1()
			.min_w_0()
			.min_h_0()
			.flex()
			.flex_col()
			.items_center()
			.justify_center()
			.gap_2()
			.child(
				div()
					.text_3xl()
					.font_weight(FontWeight::BOLD)
					.text_color(rgb(Theme::SUCCESS))
					.child(headline),
			)
			.child(div().text_color(rgb(Theme::MUTED)).child(detail))
			.into_any_element()
	}

	/// A coloured headline with a few lines below it. Text wraps, so the
	/// note fits a narrow column as well as the full width.
	fn note(
		color: u32,
		headline: impl Into<SharedString>,
		lines: impl IntoIterator<Item = String>,
	) -> Div {
		Theme::panel()
			.flex()
			.flex_col()
			.gap_1()
			.px_4()
			.py_3()
			.overflow_hidden()
			.bg(Theme::tint(color, 0.07))
			.border_color(Theme::tint(color, 0.35))
			.child(
				div()
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(rgb(color))
					.child(headline.into()),
			)
			.children(lines.into_iter().map(|line| div().text_sm().child(line)))
	}

	/// A note listing the first `shown` of `errors` in words, or nothing
	/// when there are none.
	fn problems(
		&self,
		errors: &[Error],
		headline: String,
		shown: usize,
	) -> Option<Div> {
		if errors.is_empty() {
			return None;
		}
		let folders = self.folders();
		let mut lines: Vec<_> = errors
			.iter()
			.take(shown)
			.map(|error| self.language.describe(error, folders))
			.collect();
		if errors.len() > shown {
			lines.push(self.language.more(errors.len() - shown));
		}
		Some(Self::note(Theme::DANGER, headline, lines))
	}

	/// What a sync did.
	fn report(&self, report: &SyncReport, cx: &mut Context<Self>) -> AnyElement {
		div()
			.flex()
			.flex_col()
			.gap_4()
			.child(Self::note(
				Theme::SUCCESS,
				self.language.copied(report.copied, report.bytes),
				[self.language.nothing_deleted().to_owned()],
			))
			.children(self.problems(
				&report.failed,
				self.language.not_copied(report.failed.len()),
				Self::FAILURES_SHOWN,
			))
			.child(self.compare_buttons(cx))
			.into_any_element()
	}

	/// An error that stopped the work, in words.
	fn failure(&self, error: &Error, cx: &mut Context<Self>) -> AnyElement {
		div()
			.flex()
			.flex_col()
			.gap_4()
			.child(Self::note(
				Theme::DANGER,
				self.language.failed(),
				[self.language.describe(error, self.folders())],
			))
			.child(self.compare_buttons(cx))
			.into_any_element()
	}
}

impl Render for Screen {
	fn render(
		&mut self,
		_window: &mut Window,
		cx: &mut Context<Self>,
	) -> impl IntoElement {
		div()
			.relative()
			.size_full()
			.flex()
			.flex_col()
			.gap_4()
			.p_5()
			.bg(rgb(Theme::BACKGROUND))
			.text_color(rgb(Theme::TEXT))
			.child(self.folder_cards(cx))
			.child(self.body(cx))
			.children(self.update_note(cx))
	}
}

/// One line of the list of differences: a file, or a whole folder.
#[derive(IntoElement)]
struct FindingRow {
	index: usize,
	path: SharedString,
	/// The whole path, shown when the pointer rests on the cut-off one.
	hint: SharedString,
	/// Set for a whole folder: how many files it holds.
	contents: Option<SharedString>,
	status: Status,
	/// What the status sign stands for.
	legend: SharedString,
	size: SharedString,
	/// Whether a copy includes this line. `None` when there is nothing to
	/// copy, because the line is about the target alone.
	selected: Option<bool>,
	toggle: ClickHandler,
}

impl FindingRow {
	fn new(
		index: usize,
		finding: &Finding,
		language: &dyn Language,
		toggle: ClickHandler,
	) -> Self {
		let files = finding.files.len();
		let (path, hint, contents) = if finding.whole_folder {
			let path = format!("{}/", finding.path);
			let hint = format!("{path} ({})", language.whole_folder(files));
			(path, hint, Some(language.files(files)))
		} else {
			(finding.path.clone(), finding.path.clone(), None)
		};
		let status = Status::Changed(finding.change);
		Self {
			index,
			path: path.into(),
			hint: hint.into(),
			contents: contents.map(SharedString::from),
			status,
			legend: language.status(status).into(),
			size: language.size(finding.size).into(),
			selected: finding.change.is_copied().then_some(finding.selected),
			toggle,
		}
	}
}

impl RenderOnce for FindingRow {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let hint = self.hint;
		let toggle = self.toggle;
		// What is left out of the copy steps back; its box stays clear.
		let line = div()
			.flex_1()
			.min_w_0()
			.flex()
			.items_center()
			.gap_2()
			.when(self.selected == Some(false), |line| line.opacity(0.45))
			.child(Badge::new(
				("status", self.index),
				Theme::icon(self.status),
				Theme::status(self.status),
				self.legend,
			))
			.child(
				div()
					.id(("path", self.index))
					.flex_1()
					.min_w_0()
					.overflow_hidden()
					.whitespace_nowrap()
					.text_ellipsis_middle()
					.when(self.contents.is_some(), |path| {
						path.font_weight(FontWeight::SEMIBOLD)
					})
					// A long path is cut in the middle; resting the pointer
					// on it shows all of it.
					.tooltip(move |_, cx| Hint::view(hint.clone(), cx))
					.child(self.path),
			)
			.children(self.contents.map(|contents| {
				div()
					.flex_none()
					.text_sm()
					.text_color(rgb(Theme::MUTED))
					.child(contents)
			}))
			.child(
				div()
					.flex_none()
					.min_w(rems(4.5))
					.text_right()
					.text_color(rgb(Theme::MUTED))
					.child(self.size),
			);

		div()
			.id(("finding", self.index))
			.w_full()
			.flex()
			.items_center()
			.gap_2()
			.px_3()
			.h(rems(1.9))
			.map(|row| match self.selected {
				Some(selected) => row
					.cursor_pointer()
					.hover(|style| style.bg(rgb(Theme::BACKGROUND)))
					.on_click(move |event, window, cx| toggle(event, window, cx))
					.child(Checkbox::new(selected)),
				// Keeps the signs of all lines in one column.
				None => row.child(div().flex_none().size(rems(Checkbox::SIZE))),
			})
			.child(line)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::engine::{Change, Transfer};

	impl Phase {
		fn working(activity: Activity) -> Self {
			Self::Working(Job::frozen(activity, Duration::ZERO))
		}
	}

	impl Diff {
		fn with(findings: Vec<Finding>) -> Self {
			Self {
				findings,
				..Self::default()
			}
		}
	}

	impl Finding {
		fn missing() -> Self {
			Self {
				path: "a.jpg".into(),
				change: Change::MissingInTarget,
				whole_folder: false,
				size: 1,
				files: Vec::new(),
				selected: true,
			}
		}
	}

	#[test]
	fn the_lane_rests_until_something_runs() {
		assert_eq!(Phase::Idle.motion(), Motion::Still);
		assert_eq!(Phase::Failed(Error::SameFolder).motion(), Motion::Still);
	}

	#[test]
	fn the_lane_shows_reading_while_comparing() {
		let scanning = Phase::working(Activity::comparing(None));
		let verifying = Phase::working(Activity::Verifying(Transfer::default()));

		assert_eq!(scanning.motion(), Motion::Comparing);
		assert_eq!(verifying.motion(), Motion::Comparing);
	}

	#[test]
	fn the_lane_shows_files_travelling_while_copying() {
		let copying = Phase::working(Activity::copying());

		assert_eq!(copying.motion(), Motion::Copying);
	}

	#[test]
	fn the_lane_celebrates_only_when_the_folders_match() {
		let matching = Phase::Compared(Diff::with(Vec::new()));
		let differing = Phase::Compared(Diff::with(vec![Finding::missing()]));

		assert_eq!(matching.motion(), Motion::Done);
		assert_eq!(differing.motion(), Motion::Still);
	}

	#[test]
	fn the_lane_celebrates_a_copy_only_when_nothing_failed() {
		let clean = Phase::Copied(SyncReport::default());
		let partial = Phase::Copied(SyncReport {
			failed: vec![Error::Cancelled],
			..Default::default()
		});

		assert_eq!(clean.motion(), Motion::Done);
		assert_eq!(partial.motion(), Motion::Still);
	}
}
