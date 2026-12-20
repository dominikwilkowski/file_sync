//! The screen. Everything the user sees or reads lives below this module.

mod about;
mod activity;
mod launch;
mod layout;
mod motion;
#[cfg(feature = "preview")]
mod preview;
mod remembered;
mod screen;
mod status;
mod texts;
mod theme;
mod update_center;
mod update_offer;
mod widgets;

#[cfg(test)]
pub(crate) mod tests;

#[cfg(feature = "preview")]
pub use preview::Preview;
pub use screen::Screen;
