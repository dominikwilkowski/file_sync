use std::{io, sync::Arc};

/// Everything that can go wrong while looking for or installing an update.
///
/// There is no text for people in here: the UI words each variant in the
/// user's language.
#[derive(Debug, Clone)]
pub enum Error {
	Unreachable,
	BadResponse,
	NotInstallable,
	Untrusted,
	Write { source: Arc<io::Error> },
	Tool { tool: &'static str },
}

impl Error {
	/// For `map_err`: an I/O error while putting an update in place.
	pub(super) fn write(source: io::Error) -> Self {
		Self::Write {
			source: Arc::new(source),
		}
	}
}
