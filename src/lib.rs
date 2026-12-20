//! Compare two folders and copy what is missing from one to the other.
//!
//! `engine` is plain synchronous Rust that knows nothing about the screen.
//! `ui` is the GPUI layer on top and the only place with user-facing text.

pub mod engine;
pub mod ui;
pub mod update;
