//! Fixtures for tests. This module is compiled only under `cfg(test)` and
//! never becomes part of the app.

mod pair;
mod recorder;

pub use pair::Pair;
pub use recorder::Recorder;
