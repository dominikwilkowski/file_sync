//! Compare two folders and copy what is missing from one to the other.
//!
//! `engine` is plain synchronous Rust that knows nothing about the screen.
//! `update` finds and installs newer versions of the app. `ui` is the GPUI
//! layer on top and the only place with user-facing text.
//!
//! Only `ui` is public, and of it only what starts the app. Everything
//! else is private to the crate, so the compiler reports what is unused.

mod engine;
pub mod ui;
mod update;
