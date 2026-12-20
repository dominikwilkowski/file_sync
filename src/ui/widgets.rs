//! The few building blocks the screen is made of.

use std::time::Duration;

use gpui::{
	Animation, AnimationExt, AnyView, App, ClickEvent, Context, ElementId,
	FontWeight, IntoElement, Render, RenderOnce, SharedString, Window, div,
	ease_in_out, prelude::*, relative, rems, rgb,
};

use super::theme::Theme;

pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A large, clearly labelled button. Disabled buttons stay in place, greyed.
#[derive(IntoElement)]
pub struct Button {
	id: ElementId,
	label: SharedString,
	primary: bool,
	compact: bool,
	enabled: bool,
	on_click: Option<ClickHandler>,
}

impl Button {
	pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
		Self {
			id: id.into(),
			label: label.into(),
			primary: false,
			compact: false,
			enabled: true,
			on_click: None,
		}
	}

	/// Makes this the one filled button of the current state.
	pub fn primary(mut self, primary: bool) -> Self {
		self.primary = primary;
		self
	}

	/// A smaller button for a place where it must not crowd its neighbours.
	pub fn compact(mut self, compact: bool) -> Self {
		self.compact = compact;
		self
	}

	pub fn enabled(mut self, enabled: bool) -> Self {
		self.enabled = enabled;
		self
	}

	pub fn on_click(
		mut self,
		handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
	) -> Self {
		self.on_click = Some(Box::new(handler));
		self
	}
}

impl RenderOnce for Button {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let (fill, pressed, text, border) = match (self.enabled, self.primary) {
			(false, _) => (
				Theme::DISABLED,
				Theme::DISABLED,
				Theme::DISABLED_TEXT,
				Theme::DISABLED,
			),
			(true, true) => {
				(Theme::READ, Theme::READ_PRESSED, Theme::SURFACE, Theme::READ)
			},
			(true, false) => {
				(Theme::SURFACE, Theme::BACKGROUND, Theme::TEXT, Theme::BORDER)
			},
		};
		let on_click = self.on_click.filter(|_| self.enabled);

		div()
			.id(self.id)
			.flex_none()
			.map(|button| match self.compact {
				true => button.px_4().py_1(),
				false => button.px_6().py_3(),
			})
			.rounded_xl()
			.border_1()
			.border_color(rgb(border))
			.bg(rgb(fill))
			.text_color(rgb(text))
			.font_weight(FontWeight::SEMIBOLD)
			.when_some(on_click, |button, on_click| {
				button
					.cursor_pointer()
					.hover(|style| style.bg(rgb(pressed)))
					.on_click(move |event, window, cx| on_click(event, window, cx))
			})
			.child(self.label)
	}
}

/// A bar that fills up, or slides back and forth while the end is unknown.
#[derive(IntoElement)]
pub struct ProgressBar {
	fraction: Option<f32>,
}

impl ProgressBar {
	/// Width of the sliding piece, as a share of the track.
	const SLIDER: f32 = 0.3;

	pub fn new(fraction: Option<f32>) -> Self {
		Self { fraction }
	}
}

impl RenderOnce for ProgressBar {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let track = div()
			.relative()
			.w_full()
			.h(rems(0.6))
			.rounded_full()
			.overflow_hidden()
			.bg(rgb(Theme::BORDER));
		let filling = div().h_full().rounded_full().bg(rgb(Theme::READ));

		match self.fraction {
			Some(fraction) => {
				track.child(filling.w(relative(fraction.clamp(0.0, 1.0))))
			},
			None => track.child(
				filling.absolute().top_0().w(relative(Self::SLIDER)).with_animation(
					"sliding",
					Animation::new(Duration::from_millis(1400))
						.repeat()
						.with_easing(ease_in_out),
					|slider, time| {
						let travel = 1.0 + Self::SLIDER;
						slider.left(relative(travel * time - Self::SLIDER))
					},
				),
			),
		}
	}
}

/// A small round sign in a status colour. What it stands for shows when
/// the pointer rests on it.
#[derive(IntoElement)]
pub struct Badge {
	id: ElementId,
	icon: &'static str,
	color: u32,
	hint: SharedString,
}

impl Badge {
	pub fn new(
		id: impl Into<ElementId>,
		icon: &'static str,
		color: u32,
		hint: impl Into<SharedString>,
	) -> Self {
		Self {
			id: id.into(),
			icon,
			color,
			hint: hint.into(),
		}
	}
}

impl RenderOnce for Badge {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let hint = self.hint;
		div()
			.id(self.id)
			.flex_none()
			.size(rems(1.4))
			.flex()
			.items_center()
			.justify_center()
			.rounded_full()
			.bg(Theme::tint(self.color, 0.14))
			.text_color(rgb(self.color))
			.font_weight(FontWeight::BOLD)
			.tooltip(move |_, cx| Hint::view(hint.clone(), cx))
			.child(self.icon)
	}
}

/// A small box with a tick in it, or empty. It only shows a choice; taking
/// the click is up to whatever it sits in.
#[derive(IntoElement)]
pub struct Checkbox {
	checked: bool,
}

impl Checkbox {
	/// Width and height, in font sizes.
	pub const SIZE: f32 = 1.15;

	pub fn new(checked: bool) -> Self {
		Self { checked }
	}
}

impl RenderOnce for Checkbox {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let (fill, border) = match self.checked {
			true => (Theme::READ, Theme::READ),
			false => (Theme::SURFACE, Theme::DISABLED_TEXT),
		};
		div()
			.flex_none()
			.size(rems(Self::SIZE))
			.flex()
			.items_center()
			.justify_center()
			.rounded_md()
			.border_2()
			.border_color(rgb(border))
			.bg(rgb(fill))
			.text_sm()
			.font_weight(FontWeight::BOLD)
			.text_color(rgb(Theme::SURFACE))
			.when(self.checked, |checkbox| checkbox.child("✓"))
	}
}

/// One line of the summary of a comparison: the sign of a status, how many
/// files have it, and its name.
#[derive(IntoElement)]
pub struct Stat {
	badge: Badge,
	number: SharedString,
	label: SharedString,
	color: u32,
}

impl Stat {
	pub fn new(
		badge: Badge,
		number: impl Into<SharedString>,
		label: impl Into<SharedString>,
	) -> Self {
		Self {
			color: badge.color,
			badge,
			number: number.into(),
			label: label.into(),
		}
	}
}

impl RenderOnce for Stat {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		div()
			.flex()
			.items_center()
			.gap_2()
			.child(self.badge)
			.child(
				div()
					.flex_none()
					.text_lg()
					.font_weight(FontWeight::BOLD)
					.text_color(rgb(self.color))
					.child(self.number),
			)
			.child(div().min_w_0().truncate().child(self.label))
	}
}

/// The small box that appears next to the pointer with text that did not
/// fit where it belongs.
pub struct Hint {
	text: SharedString,
}

impl Hint {
	/// Builds the view an element's `tooltip` asks for.
	pub fn view(text: SharedString, cx: &mut App) -> AnyView {
		cx.new(|_| Self { text }).into()
	}
}

impl Render for Hint {
	fn render(
		&mut self,
		_window: &mut Window,
		_cx: &mut Context<Self>,
	) -> impl IntoElement {
		div()
			.max_w(rems(40.0))
			.px_3()
			.py_1()
			.rounded_md()
			.bg(rgb(Theme::TEXT))
			.text_color(rgb(Theme::SURFACE))
			.text_sm()
			.child(self.text.clone())
	}
}
