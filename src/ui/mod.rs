//! The screen. Everything the user sees or reads lives below this module.

mod activity;
mod layout;
mod motion;
#[cfg(feature = "preview")]
mod preview;
mod remembered;
mod screen;
mod texts;
mod theme;
mod widgets;

#[cfg(feature = "preview")]
pub use preview::Preview;
pub use screen::Screen;
