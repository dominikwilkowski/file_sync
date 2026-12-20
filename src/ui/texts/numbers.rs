/// How a language writes numbers and file sizes.
#[derive(Debug, Clone, Copy)]
pub struct Numbers {
	/// Between groups of three digits: `12.431` or `12,431`.
	pub thousands: char,
	/// Before the decimals: `4,2` or `4.2`.
	pub decimal: char,
	/// The unit of the smallest sizes, for one and for several.
	pub byte: &'static str,
	pub bytes: &'static str,
}

impl Numbers {
	const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];

	/// A whole number with thousands separators.
	pub fn count(&self, number: usize) -> String {
		let digits = number.to_string();
		let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
		for (index, digit) in digits.chars().enumerate() {
			if index > 0 && (digits.len() - index).is_multiple_of(3) {
				grouped.push(self.thousands);
			}
			grouped.push(digit);
		}
		grouped
	}

	/// A file size the way Finder shows it, in decimal units.
	pub fn size(&self, bytes: u64) -> String {
		match bytes {
			1 => return format!("1 {}", self.byte),
			0..1_000 => return format!("{bytes} {}", self.bytes),
			_ => {},
		}

		let mut value = bytes as f64 / 1_000.0;
		let mut unit = 0;
		loop {
			// Kilobytes and anything from a hundred up are shown whole,
			// smaller values with one decimal.
			let whole = unit == 0 || value >= 99.95;
			let shown = if whole {
				value.round()
			} else {
				(value * 10.0).round() / 10.0
			};
			if shown < 1_000.0 || unit == Self::UNITS.len() - 1 {
				let number = if whole {
					format!("{shown:.0}")
				} else {
					format!("{shown:.1}").replace('.', &self.decimal.to_string())
				};
				return format!("{number} {}", Self::UNITS[unit]);
			}
			value /= 1_000.0;
			unit += 1;
		}
	}
}
