use super::{English, German, Language};

/// Chooses the language the app speaks.
pub struct Locale;

impl Locale {
	/// Every language the app has.
	pub const LANGUAGES: [&'static dyn Language; 2] = [&English, &German];
	/// What the app speaks when the user prefers none of its languages.
	const FALLBACK: &'static dyn Language = &English;

	/// The language of this system: the first of the user's preferred
	/// languages that the app speaks, or English if there is none.
	///
	/// macOS keeps that list under System Settings → Language & Region, and
	/// lets the user override it for a single app there.
	pub fn system() -> &'static dyn Language {
		Self::pick(sys_locale::get_locales())
	}

	/// The first of `preferred` that the app speaks. Entries are language
	/// tags such as `de-DE`; only the language part counts.
	pub fn pick(
		preferred: impl IntoIterator<Item = String>,
	) -> &'static dyn Language {
		preferred
			.into_iter()
			.find_map(|tag| {
				let wanted = tag.split(['-', '_']).next()?.to_lowercase();
				Self::LANGUAGES.into_iter().find(|language| language.code() == wanted)
			})
			.unwrap_or(Self::FALLBACK)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	impl Locale {
		/// The code of the language picked for a list of preferences.
		fn code_for(preferred: &[&str]) -> &'static str {
			Self::pick(preferred.iter().map(|tag| tag.to_string())).code()
		}
	}

	#[test]
	fn a_german_system_gets_german() {
		assert_eq!(Locale::code_for(&["de-DE"]), "de");
		assert_eq!(Locale::code_for(&["de"]), "de");
		assert_eq!(Locale::code_for(&["de_AT"]), "de");
		assert_eq!(Locale::code_for(&["DE-ch"]), "de");
	}

	#[test]
	fn an_english_system_gets_english() {
		assert_eq!(Locale::code_for(&["en-AU"]), "en");
		assert_eq!(Locale::code_for(&["en-GB"]), "en");
	}

	#[test]
	fn the_first_language_the_app_speaks_wins() {
		assert_eq!(Locale::code_for(&["fr-FR", "de-CH", "en-US"]), "de");
		assert_eq!(Locale::code_for(&["en-US", "de-DE"]), "en");
		assert_eq!(Locale::code_for(&["de-DE", "en-US"]), "de");
	}

	#[test]
	fn any_other_system_gets_english() {
		assert_eq!(Locale::code_for(&["fr-FR"]), "en");
		assert_eq!(Locale::code_for(&["ja-JP", "zh-Hans"]), "en");
		assert_eq!(Locale::code_for(&[]), "en");
	}

	#[test]
	fn only_the_whole_language_part_counts() {
		// Lower Sorbian and Dzongkha merely start like German.
		assert_eq!(Locale::code_for(&["dsb-DE"]), "en");
		assert_eq!(Locale::code_for(&["dz-BT", "de-DE"]), "de");
	}

	#[test]
	fn the_system_has_some_language() {
		assert!(["de", "en"].contains(&Locale::system().code()));
	}
}
