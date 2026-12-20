//! Fixtures for tests. This module is compiled only under `cfg(test)` and
//! never becomes part of the app.

mod fake_app;
mod fake_server;

pub use fake_app::FakeApp;
pub use fake_server::FakeServer;
