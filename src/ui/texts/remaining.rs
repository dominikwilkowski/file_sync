use std::time::Duration;

/// How long something still takes, rounded to what is worth saying.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remaining {
	LessThanAMinute,
	Minutes(u64),
	Hours(u64),
}

impl Remaining {
	/// Whole minutes, rounded up, for up to an hour and a half; whole
	/// hours, rounded to the nearest, beyond that.
	pub fn of(time: Duration) -> Self {
		let minutes = time.as_secs().div_ceil(60);
		match minutes {
			_ if time.as_secs() < 60 => Self::LessThanAMinute,
			..90 => Self::Minutes(minutes),
			_ => Self::Hours((minutes + 30) / 60),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn time_is_given_in_round_minutes_or_hours() {
		let after = |seconds| Remaining::of(Duration::from_secs(seconds));

		assert_eq!(after(20), Remaining::LessThanAMinute);
		assert_eq!(after(60), Remaining::Minutes(1));
		assert_eq!(after(200), Remaining::Minutes(4));
		assert_eq!(after(60 * 60), Remaining::Minutes(60));
		assert_eq!(after(89 * 60), Remaining::Minutes(89));
		assert_eq!(after(100 * 60), Remaining::Hours(2));
		assert_eq!(after(5 * 3600), Remaining::Hours(5));
	}
}
