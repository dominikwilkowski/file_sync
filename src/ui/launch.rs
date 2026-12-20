//! Starting the app: its menu, its window, and when it quits.

use std::sync::Arc;

use gpui::{
	App, Bounds, KeyBinding, Menu, MenuItem, QuitMode, TitlebarOptions,
	WindowBounds, WindowOptions, actions, prelude::*, px, size,
};
use gpui_platform::application;

use super::{
	about::About, remembered::Remembered, screen::Screen, texts::Locale,
	theme::Theme, update_center::UpdateCenter,
};
use crate::update::Updater;

actions!(file_sync, [Quit, ShowAbout]);

impl Screen {
	/// Opens the app's window and runs until it is closed.
	pub fn launch() {
		application().with_quit_mode(QuitMode::Explicit).run(|cx: &mut App| {
			let name = env!("CARGO_PKG_NAME");
			let language = Locale::system();
			let updates =
				cx.new(|cx| UpdateCenter::new(Arc::new(Updater::for_this_app()), cx));

			cx.on_action(|_: &Quit, cx| cx.quit());
			cx.on_action({
				let updates = updates.clone();
				move |_: &ShowAbout, cx| About::show(language, updates.clone(), cx)
			});
			cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
			cx.set_menus([Menu::new(name).items([
				MenuItem::action(language.about(name), ShowAbout),
				MenuItem::separator(),
				MenuItem::action(language.quit(), Quit),
			])]);
			// The app is its main window: once that is closed, the About
			// window does not keep it running.
			cx.on_window_closed(|cx, _| {
				let main_window_open = cx
					.windows()
					.into_iter()
					.any(|window| window.downcast::<Self>().is_some());
				if !main_window_open {
					cx.quit();
				}
			})
			.detach();

			let (width, height) = Theme::WINDOW;
			let (min_width, min_height) = Theme::WINDOW_MIN;
			let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
			let options = WindowOptions {
				window_bounds: Some(WindowBounds::Windowed(bounds)),
				window_min_size: Some(size(px(min_width), px(min_height))),
				titlebar: Some(TitlebarOptions {
					title: Some(name.into()),
					..Default::default()
				}),
				..Default::default()
			};
			cx.open_window(options, |window, cx| {
				window.set_rem_size(px(Theme::FONT_SIZE));
				cx.new(|cx| {
					Screen::new(Remembered::config_file(), language, updates, cx)
				})
			})
			.detach_and_log_err(cx);
			cx.activate(true);
		});
	}
}
