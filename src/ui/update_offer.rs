//! The note that a newer version exists, with the button to get it. Shown
//! on the main screen and in the About window.

use gpui::{
	App, Entity, FontWeight, IntoElement, RenderOnce, SharedString, Window, div,
	prelude::*, rgb,
};

use super::{
	texts::Language,
	theme::Theme,
	update_center::{UpdateCenter, UpdateState},
	widgets::Button,
};

#[derive(IntoElement)]
pub struct UpdateOffer {
	language: &'static dyn Language,
	updates: Entity<UpdateCenter>,
	/// Whether the offer can be put away for now.
	postponable: bool,
}

impl UpdateOffer {
	pub fn new(
		language: &'static dyn Language,
		updates: Entity<UpdateCenter>,
	) -> Self {
		Self {
			language,
			updates,
			postponable: false,
		}
	}

	/// Adds a button that puts the offer away until the next check.
	pub fn postponable(mut self) -> Self {
		self.postponable = true;
		self
	}

	/// True when there is an update to act on: one on offer, being
	/// installed, or one that failed to install.
	pub fn has_something(updates: &UpdateCenter) -> bool {
		matches!(
			updates.state,
			UpdateState::Available(_)
				| UpdateState::Installing(_)
				| UpdateState::InstallFailed(..)
		)
	}

	/// The button that gets the update: installing it where this copy of
	/// the app can replace itself, opening the download page where not.
	fn get(&self, label: &'static str, center: &UpdateCenter) -> Button {
		let get = Button::new("update-get", label).compact(true).primary(true);
		if center.can_install() {
			let updates = self.updates.clone();
			get.enabled(!center.is_busy()).on_click(move |_, _, cx| {
				updates.update(cx, |updates, cx| updates.install(cx));
			})
		} else {
			let page = center.download_page().unwrap_or_default();
			get.on_click(move |_, _, cx| cx.open_url(&page))
		}
	}
}

impl RenderOnce for UpdateOffer {
	fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
		let words = self.language;
		let center = self.updates.read(cx);
		let installable = center.can_install();

		// What to say, what to add in small print, and what the button says.
		let (headline, detail, action): (SharedString, Option<String>, _) =
			match &center.state {
				UpdateState::Available(release) => {
					let action = match installable {
						true => words.update_now(),
						false => words.download_update(),
					};
					let waits = (installable && center.is_busy())
						.then(|| words.update_waits().to_owned());
					(words.update_available(release.version).into(), waits, Some(action))
				},
				UpdateState::Installing(release) => {
					(words.installing_update(release.version).into(), None, None)
				},
				UpdateState::InstallFailed(_, error) => (
					words.update_failed().into(),
					Some(words.describe_update(error)),
					Some(words.try_again()),
				),
				_ => return div(),
			};

		let buttons = action.map(|label| {
			let updates = self.updates.clone();
			div().flex().items_center().gap_2().child(self.get(label, center)).when(
				self.postponable,
				|buttons| {
					buttons.child(
						Button::new("update-later", words.update_later())
							.compact(true)
							.on_click(move |_, _, cx| {
								updates.update(cx, |updates, cx| updates.postpone(cx));
							}),
					)
				},
			)
		});

		div()
			.flex()
			.flex_col()
			.gap_2()
			.child(div().font_weight(FontWeight::SEMIBOLD).child(headline))
			.children(detail.map(|detail| {
				div().text_sm().text_color(rgb(Theme::MUTED)).child(detail)
			}))
			.children(buttons)
	}
}
