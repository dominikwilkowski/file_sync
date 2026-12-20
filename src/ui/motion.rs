//! The lane between the two folders. It shows which way data moves, and
//! that something is happening.

use std::time::Duration;

use gpui::{
	Animation, AnimationExt, App, FontWeight, IntoElement, RenderOnce, Window,
	bounce, div, ease_in_out, prelude::*, relative, rems, rgb,
};

use super::theme::Theme;

/// What the lane is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
	/// Nothing is running: an arrow from source to target.
	Still,
	/// Both folders are being read: dots glide back and forth.
	Comparing,
	/// Files travel from the source into the target.
	Copying,
	/// Both folders match: a check mark pops in.
	Done,
}

#[derive(IntoElement)]
pub struct Connector {
	motion: Motion,
}

impl Connector {
	const WIDTH: f32 = 6.0;
	const HEIGHT: f32 = 3.0;
	const PIECES: usize = 3;

	pub fn new(motion: Motion) -> Self {
		Self { motion }
	}

	/// One of the dots that glide between the folders while comparing.
	fn dot(index: usize) -> impl IntoElement {
		const SIZE: f32 = 0.55;
		div()
			.absolute()
			.top(rems((Self::HEIGHT - SIZE) / 2.0))
			.size(rems(SIZE))
			.rounded_full()
			.bg(rgb(Theme::READ))
			.opacity(1.0 - index as f32 * 0.28)
			.with_animation(
				("dot", index),
				Animation::new(Duration::from_millis(1900)).repeat(),
				move |dot, time| {
					// Each dot trails the one before it a little.
					let time = (time + 1.0 - index as f32 * 0.07).fract();
					let position = bounce(ease_in_out)(time);
					dot.left(relative(0.04 + 0.82 * position))
				},
			)
	}

	/// One of the little pictures that travel into the target while copying.
	fn tile(index: usize) -> impl IntoElement {
		const WIDTH: f32 = 1.15;
		const HEIGHT: f32 = 0.9;
		div()
			.absolute()
			.top(rems((Self::HEIGHT - HEIGHT) / 2.0))
			.w(rems(WIDTH))
			.h(rems(HEIGHT))
			.rounded_md()
			.with_animation(
				("tile", index),
				Animation::new(Duration::from_millis(2100)).repeat(),
				move |tile, time| {
					let time = (time + index as f32 / Self::PIECES as f32).fract();
					// Fade in at the source and out at the target.
					let fade = (time * 5.0).min((1.0 - time) * 5.0).min(1.0);
					let color = Theme::blend(Theme::READ, Theme::WRITE, time);
					tile.left(relative(0.82 * ease_in_out(time))).bg(color.opacity(fade))
				},
			)
	}

	/// The check mark shown when everything matches.
	fn check() -> impl IntoElement {
		div()
			.flex()
			.items_center()
			.justify_center()
			.rounded_full()
			.bg(rgb(Theme::SUCCESS))
			.text_color(rgb(Theme::SURFACE))
			.font_weight(FontWeight::BOLD)
			.child("✓")
			.with_animation(
				"check",
				Animation::new(Duration::from_millis(450)).with_easing(Self::overshoot),
				|badge, scale| {
					badge.size(rems(2.4 * scale)).text_size(rems(1.4 * scale))
				},
			)
	}

	/// Eases out past the end and settles back, for a little bounce.
	fn overshoot(time: f32) -> f32 {
		const TENSION: f32 = 1.70158;
		let back = time - 1.0;
		1.0 + (TENSION + 1.0) * back.powi(3) + TENSION * back.powi(2)
	}
}

impl RenderOnce for Connector {
	fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
		let lane =
			div().relative().flex_none().w(rems(Self::WIDTH)).h(rems(Self::HEIGHT));
		let centered =
			|lane: gpui::Div| lane.flex().items_center().justify_center();

		match self.motion {
			Motion::Still => centered(lane)
				.child(div().text_3xl().text_color(rgb(Theme::MUTED)).child("→")),
			Motion::Comparing => lane.children((0..Self::PIECES).map(Self::dot)),
			Motion::Copying => lane.children((0..Self::PIECES).map(Self::tile)),
			Motion::Done => centered(lane).child(Self::check()),
		}
	}
}
