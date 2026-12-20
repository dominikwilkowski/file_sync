use std::fmt;

/// A released version of the app: three numbers, compared in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
	major: u64,
	minor: u64,
	patch: u64,
}

impl Version {
	/// The version this copy of the app was built as.
	pub fn current() -> Self {
		Self::parse(env!("CARGO_PKG_VERSION"))
			.expect("the version in Cargo.toml is three plain numbers")
	}

	/// Reads `1.2.3`, with or without a leading `v`. Anything else, such as
	/// a pre-release like `1.2.3-beta1`, is not a version the app updates to.
	pub fn parse(text: &str) -> Option<Self> {
		let numbers = text.strip_prefix('v').unwrap_or(text);
		let mut parts = numbers.split('.').map(Self::number);
		let version = Self {
			major: parts.next()??,
			minor: parts.next()??,
			patch: parts.next()??,
		};
		parts.next().is_none().then_some(version)
	}

	/// One of the three numbers: digits and nothing else.
	fn number(part: &str) -> Option<u64> {
		let plain =
			!part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
		plain.then(|| part.parse().ok()).flatten()
	}
}

impl fmt::Display for Version {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	impl Version {
		pub(crate) fn of(major: u64, minor: u64, patch: u64) -> Self {
			Self {
				major,
				minor,
				patch,
			}
		}
	}

	#[test]
	fn reads_three_numbers_with_or_without_a_leading_v() {
		assert_eq!(Version::parse("1.2.3"), Some(Version::of(1, 2, 3)));
		assert_eq!(Version::parse("v1.2.3"), Some(Version::of(1, 2, 3)));
		assert_eq!(Version::parse("v10.0.42"), Some(Version::of(10, 0, 42)));
	}

	#[test]
	fn anything_else_is_not_a_version() {
		for text in [
			"",
			"v",
			"1.2",
			"1.2.3.4",
			"1.2.x",
			"v1.2.3-beta1",
			"1.2.3 ",
			"V1.2.3",
			"vv1.2.3",
			"1..3",
			"-1.2.3",
			"+1.2.3",
		] {
			assert_eq!(Version::parse(text), None, "{text:?}");
		}
	}

	#[test]
	fn versions_compare_number_by_number() {
		assert!(Version::of(1, 10, 0) > Version::of(1, 9, 9));
		assert!(Version::of(2, 0, 0) > Version::of(1, 99, 99));
		assert!(Version::of(1, 0, 1) > Version::of(1, 0, 0));
		assert_eq!(Version::of(1, 2, 3), Version::of(1, 2, 3));
	}

	#[test]
	fn is_written_without_the_v() {
		assert_eq!(Version::of(1, 2, 3).to_string(), "1.2.3");
	}

	#[test]
	fn the_app_knows_its_own_version() {
		assert_eq!(Version::current().to_string(), env!("CARGO_PKG_VERSION"));
	}
}
