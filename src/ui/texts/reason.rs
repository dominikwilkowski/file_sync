use std::io;

/// Why reading or writing failed, as far as it can be put in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
	NoPermission,
	Missing,
	NoSpace,
	ReadOnly,
	NameNotAllowed,
	Disconnected,
	/// Anything else, with what the system says about it.
	Unexpected(String),
}

impl Reason {
	pub fn of(error: &io::Error) -> Self {
		use io::ErrorKind::*;
		match error.kind() {
			PermissionDenied => Self::NoPermission,
			NotFound => Self::Missing,
			StorageFull | QuotaExceeded => Self::NoSpace,
			ReadOnlyFilesystem => Self::ReadOnly,
			InvalidFilename => Self::NameNotAllowed,
			TimedOut | NotConnected | ConnectionReset | ConnectionAborted
			| NetworkDown | NetworkUnreachable | HostUnreachable | BrokenPipe => {
				Self::Disconnected
			},
			_ => Self::Unexpected(error.to_string()),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn everyday_failures_have_a_plain_reason() {
		let reason = |kind: io::ErrorKind| Reason::of(&kind.into());

		assert_eq!(reason(io::ErrorKind::PermissionDenied), Reason::NoPermission);
		assert_eq!(reason(io::ErrorKind::NotFound), Reason::Missing);
		assert_eq!(reason(io::ErrorKind::StorageFull), Reason::NoSpace);
		assert_eq!(reason(io::ErrorKind::QuotaExceeded), Reason::NoSpace);
	}

	#[test]
	fn a_dropped_connection_is_one_reason_however_it_shows() {
		for kind in [
			io::ErrorKind::TimedOut,
			io::ErrorKind::NotConnected,
			io::ErrorKind::NetworkDown,
			io::ErrorKind::BrokenPipe,
		] {
			assert_eq!(Reason::of(&kind.into()), Reason::Disconnected, "{kind:?}");
		}
	}

	#[test]
	fn anything_else_keeps_what_the_system_says() {
		let error = io::Error::other("english detail");

		assert_eq!(Reason::of(&error), Reason::Unexpected("english detail".into()));
	}
}
