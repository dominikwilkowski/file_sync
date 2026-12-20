//! Colours and sizes. One light scheme, chosen to be calm and legible.

use gpui::{Div, Hsla, div, prelude::*, rgb};

use super::status::Status;
use crate::engine::{Change, Side};

pub struct Theme;

impl Theme {
	/// Base font size in pixels. Everything on screen scales from this.
	pub const FONT_SIZE: f32 = 18.0;

	/// Width and height the window opens with, and the smallest it may get.
	pub const WINDOW: (f32, f32) = (1180.0, 880.0);
	pub const WINDOW_MIN: (f32, f32) = (1000.0, 740.0);

	pub const BACKGROUND: u32 = 0xF5F5F7;
	pub const SURFACE: u32 = 0xFFFFFF;
	pub const BORDER: u32 = 0xE0E0E6;
	pub const TEXT: u32 = 0x1D1D1F;
	pub const MUTED: u32 = 0x6E6E73;

	/// Reading: the source, and everything that is safe to press.
	pub const READ: u32 = 0x0071E3;
	pub const READ_PRESSED: u32 = 0x0062C4;
	/// Writing: the target, and files that get replaced there.
	pub const WRITE: u32 = 0xC2570C;
	pub const SUCCESS: u32 = 0x248A3D;
	pub const DANGER: u32 = 0xC9302C;
	pub const DISABLED: u32 = 0xE3E3E8;
	pub const DISABLED_TEXT: u32 = 0x9A9AA0;

	/// The colour that stands for one of the two folders.
	pub fn side(side: Side) -> u32 {
		match side {
			Side::Source => Self::READ,
			Side::Target => Self::WRITE,
		}
	}

	/// The colour that stands for a status.
	pub fn status(status: Status) -> u32 {
		match status {
			Status::Identical => Self::SUCCESS,
			Status::Changed(Change::MissingInTarget) => Self::READ,
			Status::Changed(Change::Different) => Self::WRITE,
			Status::Changed(Change::OnlyInTarget) => Self::MUTED,
		}
	}

	/// The sign that stands for a status: a tick for what is the same, a
	/// plus for what gets added to the target, a not-equal sign for what
	/// differs, and a plain dot for what is merely there and stays as it is.
	pub fn icon(status: Status) -> &'static str {
		match status {
			Status::Identical => "✓",
			Status::Changed(Change::MissingInTarget) => "+",
			Status::Changed(Change::Different) => "≠",
			Status::Changed(Change::OnlyInTarget) => "•",
		}
	}

	/// A white, rounded box: the surface everything else sits on.
	pub fn panel() -> Div {
		div()
			.rounded_xl()
			.bg(rgb(Self::SURFACE))
			.border_1()
			.border_color(rgb(Self::BORDER))
	}

	/// A see-through version of a colour, for soft backgrounds.
	pub fn tint(color: u32, strength: f32) -> Hsla {
		Hsla::from(rgb(color)).opacity(strength)
	}

	/// The colour `progress` of the way from one colour to another, going
	/// round the colour wheel the short way so it stays vivid in between.
	pub fn blend(from: u32, to: u32, progress: f32) -> Hsla {
		let (from, to) = (Hsla::from(rgb(from)), Hsla::from(rgb(to)));
		let mix = |from: f32, to: f32| from + (to - from) * progress;
		// Hue is a circle from 0 to 1: take the shorter arc.
		let turn = (to.h - from.h + 1.5).rem_euclid(1.0) - 0.5;
		Hsla {
			h: (from.h + turn * progress).rem_euclid(1.0),
			s: mix(from.s, to.s),
			l: mix(from.l, to.l),
			a: 1.0,
		}
	}
}
