//! Fixtures for tests. This module is compiled only under `cfg(test)` and
//! never becomes part of the app.

mod fake_updates;

pub use fake_updates::FakeUpdates;
