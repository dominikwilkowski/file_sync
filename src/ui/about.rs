//! The About window: what the app is, which version this is, where it
//! lives, and a way to look for a newer one.

use std::sync::Arc;

use gpui::{
	App, Bounds, Context, Entity, FontWeight, Image, ImageFormat, IntoElement,
	Render, Subscription, TitlebarOptions, Window, WindowBounds, WindowOptions,
	div, img, prelude::*, px, rems, rgb, size,
};

use super::{
	texts::Language,
	theme::Theme,
	update_center::{UpdateCenter, UpdateState},
	update_offer::UpdateOffer,
	widgets::Button,
};
use crate::update::Version;

pub struct About {
	language: &'static dyn Language,
	updates: Entity<UpdateCenter>,
	logo: Arc<Image>,
	_updates_seen: Subscription,
}

impl About {
	const NAME: &str = env!("CARGO_PKG_NAME");
	const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
	const LOGO: &[u8] = include_bytes!("../../assets/logo.png");
	pub(super) const SIZE: (f32, f32) = (440.0, 580.0);

	pub(super) fn new(
		language: &'static dyn Language,
		updates: Entity<UpdateCenter>,
		cx: &mut Context<Self>,
	) -> Self {
		Self {
			language,
			logo: Arc::new(Image::from_bytes(ImageFormat::Png, Self::LOGO.to_vec())),
			_updates_seen: cx.observe(&updates, |_, _, cx| cx.notify()),
			updates,
		}
	}

	/// Brings the About window to the front, opening it if it is not open.
	pub fn show(
		language: &'static dyn Language,
		updates: Entity<UpdateCenter>,
		cx: &mut App,
	) {
		let open =
			cx.windows().into_iter().find_map(|window| window.downcast::<Self>());
		if let Some(open) = open {
			open.update(cx, |_, window, _| window.activate_window()).ok();
			return;
		}

		let (width, height) = Self::SIZE;
		let options = WindowOptions {
			window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
				None,
				size(px(width), px(height)),
				cx,
			))),
			titlebar: Some(TitlebarOptions {
				title: Some(language.about(Self::NAME).into()),
				..Default::default()
			}),
			is_resizable: false,
			is_minimizable: false,
			..Default::default()
		};
		cx.open_window(options, |window, cx| {
			window.set_rem_size(px(Theme::FONT_SIZE));
			cx.new(|cx| Self::new(language, updates, cx))
		})
		.detach_and_log_err(cx);
	}

	/// The repository's address the way people read it, without the scheme.
	fn repository() -> &'static str {
		Self::REPOSITORY.trim_start_matches("https://")
	}

	/// What a check the user asked for is doing or has found, when that is
	/// not an update to act on.
	fn check_outcome(&self, cx: &App) -> Option<(u32, String)> {
		let words = self.language;
		match &self.updates.read(cx).state {
			UpdateState::Checking => {
				Some((Theme::MUTED, words.checking_for_updates().into()))
			},
			UpdateState::UpToDate => {
				Some((Theme::SUCCESS, words.up_to_date().into()))
			},
			UpdateState::CheckFailed(error) => {
				Some((Theme::DANGER, words.describe_update(error)))
			},
			_ => None,
		}
	}
}

impl Render for About {
	fn render(
		&mut self,
		_window: &mut Window,
		cx: &mut Context<Self>,
	) -> impl IntoElement {
		let words = self.language;
		let center = self.updates.read(cx);
		let idle = !matches!(
			center.state,
			UpdateState::Checking | UpdateState::Installing(_)
		);
		let has_offer = UpdateOffer::has_something(center);
		let outcome = self.check_outcome(cx);
		let updates = self.updates.clone();

		div()
			.size_full()
			.flex()
			.flex_col()
			.items_center()
			.gap_2()
			.p_6()
			.bg(rgb(Theme::BACKGROUND))
			.text_color(rgb(Theme::TEXT))
			.child(img(self.logo.clone()).flex_none().size(rems(7.0)))
			.child(div().text_2xl().font_weight(FontWeight::BOLD).child(Self::NAME))
			.child(
				div()
					.text_color(rgb(Theme::MUTED))
					.child(words.version(Version::current())),
			)
			.child(
				div()
					.id("repository")
					.text_color(rgb(Theme::READ))
					.cursor_pointer()
					.hover(|style| style.text_color(rgb(Theme::READ_PRESSED)))
					.on_click(|_, _, cx| cx.open_url(Self::REPOSITORY))
					.child(Self::repository()),
			)
			.child(
				div().mt_4().child(
					Button::new("check-for-updates", words.check_for_updates())
						.enabled(idle)
						.on_click(move |_, _, cx| {
							updates.update(cx, |updates, cx| updates.check_now(cx));
						}),
				),
			)
			.children(outcome.map(|(color, text)| {
				div().text_center().text_color(rgb(color)).child(text)
			}))
			.when(has_offer, |about| {
				about.child(
					div()
						.w_full()
						.mt_2()
						.p_4()
						.rounded_xl()
						.bg(rgb(Theme::SURFACE))
						.border_1()
						.border_color(rgb(Theme::BORDER))
						.child(UpdateOffer::new(words, self.updates.clone())),
				)
			})
	}
}
