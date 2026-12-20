use std::path::Path;

use super::{Folders, Language, Numbers, Reason, Remaining};
use crate::ui::status::Status;
use crate::{
	engine::{Change, Error, Side},
	update::{Error as UpdateError, Version},
};

/// The German wording of the app.
pub struct German;

impl Language for German {
	fn code(&self) -> &'static str {
		"de"
	}

	fn numbers(&self) -> Numbers {
		Numbers {
			thousands: '.',
			decimal: ',',
			byte: "Byte",
			bytes: "Bytes",
		}
	}

	fn quote(&self, text: &str) -> String {
		format!("„{text}“")
	}

	phrases! {
		// Folders
		no_folder: "Kein Ordner gewählt",
		choose_folder: "Ordner wählen",
		change_folder: "Ändern",
		not_connected: "Laufwerk nicht verbunden",
		top_folder: "Hauptordner",

		// Buttons
		compare: "Vergleichen",
		compare_again: "Erneut vergleichen",
		compare_thoroughly: "Gründlich prüfen",
		cancel: "Abbrechen",
		copy: "Kopieren",
		quit: "Beenden",

		// Hints below the compare buttons
		hint_choose_both: "Bitte zuerst beide Ordner wählen.",
		hint_connect: "Bitte zuerst das Laufwerk verbinden. Danach geht es hier \
			von selbst weiter.",
		hint_modes: "„Vergleichen“ prüft Name, Größe und Datum jeder Datei. \
			„Gründlich prüfen“ liest zusätzlich jede Datei vollständig und dauert \
			bei großen Ordnern mehrere Stunden.",

		// Running work
		reading_folders: "Ordner werden gelesen",
		checking_files: "Dateien werden gründlich geprüft",
		copying_files: "Dateien werden kopiert",

		// The result of a comparison
		all_identical: "Alles gleich",
		all_identical_detail: "Beide Ordner enthalten dieselben Dateien.",
		nothing_missing: "Im Ziel fehlt nichts",
		nothing_missing_detail: "Alle Dateien der Quelle sind im Ziel vorhanden. \
			Das Ziel enthält zusätzliche Dateien, die unverändert bleiben.",
		nothing_selected: "Nichts zum Kopieren ausgewählt",

		// Copying and errors
		nothing_deleted: "Im Ziel wurde nichts gelöscht.",
		failed: "Das hat nicht geklappt",

		// Updates and the About window
		check_for_updates: "Nach Updates suchen",
		checking_for_updates: "Suche nach Updates …",
		up_to_date: "Das ist die neueste Version.",
		update_now: "Aktualisieren",
		download_update: "Herunterladen",
		update_later: "Später",
		update_waits: "Erst möglich, wenn der laufende Vorgang fertig ist.",
		update_failed: "Das Update hat nicht geklappt",
		try_again: "Erneut versuchen",
	}

	fn side(&self, side: Side) -> &'static str {
		match side {
			Side::Source => "Quelle",
			Side::Target => "Ziel",
		}
	}

	fn role(&self, side: Side) -> &'static str {
		match side {
			Side::Source => "wird nur gelesen",
			Side::Target => "hier wird geschrieben",
		}
	}

	fn copy_button(&self, files: usize, bytes: u64) -> String {
		format!("{} kopieren ({})", self.files(files), self.size(bytes))
	}

	fn found(&self, files: usize) -> String {
		format!("{} gefunden", self.files(files))
	}

	fn found_of(&self, found: usize, expected: usize) -> String {
		format!("{} von etwa {} gelesen", self.count(found), self.files(expected))
	}

	fn current_folder(&self, folder: &str) -> String {
		format!("Ordner: {}", self.folder(folder))
	}

	fn verified(&self, done: usize, total: usize) -> String {
		format!("{} von {} geprüft", self.count(done), self.files(total))
	}

	fn copied_so_far(
		&self,
		done: usize,
		total: usize,
		bytes_done: u64,
		bytes_total: u64,
	) -> String {
		format!(
			"{} von {} kopiert ({} von {})",
			self.count(done),
			self.files(total),
			self.size(bytes_done),
			self.size(bytes_total)
		)
	}

	fn remaining(&self, remaining: Remaining) -> String {
		match remaining {
			Remaining::LessThanAMinute => "noch weniger als eine Minute".into(),
			Remaining::Minutes(1) => "noch etwa 1 Minute".into(),
			Remaining::Minutes(minutes) => format!("noch etwa {minutes} Minuten"),
			Remaining::Hours(hours) => format!("noch etwa {hours} Stunden"),
		}
	}

	fn files(&self, number: usize) -> String {
		match number {
			1 => "1 Datei".into(),
			_ => format!("{} Dateien", self.count(number)),
		}
	}

	fn group(&self, status: Status) -> &'static str {
		match status {
			Status::Identical => "Gleich",
			Status::Changed(Change::MissingInTarget) => "Fehlt im Ziel",
			Status::Changed(Change::Different) => "Unterschiedlich",
			Status::Changed(Change::OnlyInTarget) => "Nur im Ziel",
		}
	}

	fn effect(&self, status: Status) -> &'static str {
		match status {
			Status::Identical => "nichts zu tun",
			Status::Changed(Change::MissingInTarget) => "wird ins Ziel kopiert",
			Status::Changed(Change::Different) => "wird im Ziel ersetzt",
			Status::Changed(Change::OnlyInTarget) => "bleibt unverändert",
		}
	}

	fn whole_folder(&self, files: usize) -> String {
		format!("ganzer Ordner, {}", self.files(files))
	}

	fn unreadable(&self, number: usize) -> String {
		match number {
			1 => "1 Ordner oder Datei konnte nicht gelesen werden und fehlt im \
			      Ergebnis."
				.into(),
			_ => format!(
				"{} Ordner oder Dateien konnten nicht gelesen werden und fehlen \
				 im Ergebnis.",
				self.count(number)
			),
		}
	}

	fn more(&self, number: usize) -> String {
		format!("und {} weitere", self.count(number))
	}

	fn confirm_title(&self, files: usize) -> String {
		format!("{} ins Ziel kopieren?", self.files(files))
	}

	fn confirm_detail(
		&self,
		source: &Path,
		target: &Path,
		replaced: usize,
	) -> String {
		let mut detail =
			format!("Von: {}\nNach: {}\n\n", source.display(), target.display());
		if replaced > 0 {
			detail += &format!(
				"{} im Ziel werden ersetzt, weil sie sich von der Quelle \
				 unterscheiden.\n",
				self.files(replaced)
			);
		}
		detail + "Im Ziel wird nichts gelöscht."
	}

	fn copied(&self, files: usize, bytes: u64) -> String {
		format!("{} kopiert ({})", self.files(files), self.size(bytes))
	}

	fn not_copied(&self, files: usize) -> String {
		format!("{} konnten nicht kopiert werden:", self.files(files))
	}

	fn describe(&self, error: &Error, folders: Folders) -> String {
		match error {
			Error::FolderUnavailable { path } => format!(
				"Der Ordner {} ist nicht erreichbar. Ist das Laufwerk verbunden?",
				self.quote(&path.display().to_string())
			),
			Error::SameFolder => "Quelle und Ziel sind derselbe Ordner. Bitte \
			                      zwei verschiedene Ordner wählen."
				.into(),
			Error::NestedFolders => "Ein Ordner liegt im anderen. Bitte zwei \
			                         getrennte Ordner wählen."
				.into(),
			Error::Read { path, source } => format!(
				"{} konnte nicht gelesen werden. {}",
				self.place(path, folders),
				self.reason(Reason::of(source))
			),
			Error::Write { path, source } => format!(
				"{} konnte nicht geschrieben werden. {}",
				self.place(path, folders),
				self.reason(Reason::of(source))
			),
			Error::Cancelled => "Der Vorgang wurde abgebrochen.".into(),
		}
	}

	fn reason(&self, reason: Reason) -> String {
		match reason {
			Reason::NoPermission => "Keine Berechtigung.".into(),
			Reason::Missing => "Die Datei ist nicht mehr vorhanden.".into(),
			Reason::NoSpace => "Kein Speicherplatz mehr frei.".into(),
			Reason::ReadOnly => "Das Laufwerk ist schreibgeschützt.".into(),
			Reason::NameNotAllowed => {
				"Der Dateiname ist auf diesem Laufwerk nicht erlaubt.".into()
			},
			Reason::Disconnected => {
				"Die Verbindung zum Laufwerk wurde unterbrochen.".into()
			},
			Reason::Unexpected(error) => format!("Unerwarteter Fehler: {error}."),
		}
	}

	fn about(&self, app: &str) -> String {
		format!("Über {app}")
	}

	fn version(&self, version: Version) -> String {
		format!("Version {version}")
	}

	fn update_available(&self, version: Version) -> String {
		format!("Version {version} ist verfügbar")
	}

	fn installing_update(&self, version: Version) -> String {
		format!("Version {version} wird installiert …")
	}

	fn describe_update(&self, error: &UpdateError) -> String {
		match error {
			UpdateError::Unreachable => {
				"Die Update-Seite ist nicht erreichbar. Besteht eine \
				 Internetverbindung?"
					.into()
			},
			UpdateError::BadResponse => {
				"Die Update-Seite hat unerwartet geantwortet. Bitte später erneut \
				 versuchen."
					.into()
			},
			UpdateError::NotInstallable => {
				"Diese Kopie der App kann sich nicht selbst aktualisieren. Bitte \
				 die neue Version herunterladen."
					.into()
			},
			UpdateError::Untrusted => {
				"Das Update stammt nicht vom Herausgeber dieser App und wurde \
				 nicht installiert."
					.into()
			},
			UpdateError::Write { source } => {
				format!(
					"Die App konnte nicht ersetzt werden. {}",
					self.reason(Reason::of(source))
				)
			},
			UpdateError::Tool { tool } => {
				format!("Ein Schritt der Installation ist fehlgeschlagen ({tool}).")
			},
		}
	}
}

#[cfg(test)]
mod tests {
	use std::{io, path::PathBuf, sync::Arc};

	use super::*;

	impl German {
		/// Describes an error when no folders are chosen.
		fn describe_plain(&self, error: &Error) -> String {
			self.describe(error, Folders::default())
		}
	}

	impl Folders<'static> {
		fn chosen() -> Self {
			Self {
				source: Some(Path::new("/Volumes/Fotos1")),
				target: Some(Path::new("/Volumes/Familie/Fotos1_M")),
			}
		}
	}

	#[test]
	fn counts_get_a_dot_every_three_digits() {
		assert_eq!(German.count(0), "0");
		assert_eq!(German.count(999), "999");
		assert_eq!(German.count(1_000), "1.000");
		assert_eq!(German.count(12_431), "12.431");
		assert_eq!(German.count(1_234_567), "1.234.567");
	}

	#[test]
	fn sizes_use_decimal_units_and_a_comma() {
		assert_eq!(German.size(0), "0 Bytes");
		assert_eq!(German.size(1), "1 Byte");
		assert_eq!(German.size(999), "999 Bytes");
		assert_eq!(German.size(1_000), "1 KB");
		assert_eq!(German.size(512_400), "512 KB");
		assert_eq!(German.size(4_200_000), "4,2 MB");
		assert_eq!(German.size(1_300_000_000), "1,3 GB");
		assert_eq!(German.size(2_000_000_000_000), "2,0 TB");
	}

	#[test]
	fn sizes_of_a_hundred_and_more_drop_the_decimal() {
		assert_eq!(German.size(99_940_000), "99,9 MB");
		assert_eq!(German.size(99_960_000), "100 MB");
		assert_eq!(German.size(410_000_000), "410 MB");
	}

	#[test]
	fn sizes_never_round_up_into_a_four_digit_number() {
		assert_eq!(German.size(999_999), "1,0 MB");
		assert_eq!(German.size(999_960_000), "1,0 GB");
	}

	#[test]
	fn one_file_is_singular() {
		assert_eq!(German.files(1), "1 Datei");
		assert_eq!(German.files(0), "0 Dateien");
		assert_eq!(German.files(12_431), "12.431 Dateien");
	}

	#[test]
	fn the_chosen_folder_itself_has_a_name() {
		assert_eq!(German.folder(""), "Hauptordner");
		assert_eq!(German.folder("2019/Urlaub"), "2019/Urlaub");
		assert_eq!(German.reading(Side::Target, ""), "Ziel: Hauptordner");
		assert_eq!(
			German.reading(Side::Source, "2019/Urlaub"),
			"Quelle: 2019/Urlaub"
		);
	}

	#[test]
	fn progress_is_told_in_whole_sentences() {
		assert_eq!(German.found(12_431), "12.431 Dateien gefunden");
		assert_eq!(
			German.found_of(412_000, 537_464),
			"412.000 von etwa 537.464 Dateien gelesen"
		);
		assert_eq!(
			German.verified(1_204, 12_470),
			"1.204 von 12.470 Dateien geprüft"
		);
		assert_eq!(
			German.copied_so_far(12, 39, 410_000_000, 1_300_000_000),
			"12 von 39 Dateien kopiert (410 MB von 1,3 GB)"
		);
	}

	#[test]
	fn time_remaining_has_a_singular_and_a_plural() {
		assert_eq!(
			German.remaining(Remaining::LessThanAMinute),
			"noch weniger als eine Minute"
		);
		assert_eq!(German.remaining(Remaining::Minutes(1)), "noch etwa 1 Minute");
		assert_eq!(German.remaining(Remaining::Minutes(4)), "noch etwa 4 Minuten");
		assert_eq!(German.remaining(Remaining::Hours(2)), "noch etwa 2 Stunden");
	}

	#[test]
	fn a_status_is_explained_by_its_name_and_what_a_sync_does() {
		assert_eq!(
			German.status(Status::Changed(Change::MissingInTarget)),
			"Fehlt im Ziel: wird ins Ziel kopiert"
		);
	}

	#[test]
	fn a_whole_folder_says_how_many_files_it_holds() {
		assert_eq!(German.whole_folder(1_234), "ganzer Ordner, 1.234 Dateien");
		assert_eq!(German.whole_folder(1), "ganzer Ordner, 1 Datei");
	}

	#[test]
	fn the_copy_button_says_how_much_is_copied() {
		assert_eq!(
			German.copy_button(39, 1_300_000_000),
			"39 Dateien kopieren (1,3 GB)"
		);
		assert_eq!(German.copy_button(1, 4_200_000), "1 Datei kopieren (4,2 MB)");
	}

	#[test]
	fn the_confirmation_names_both_folders_and_promises_no_deletion() {
		let text = German.confirm_detail(
			Path::new("/Users/eltern/Fotos"),
			Path::new("/Volumes/NAS/Fotos"),
			0,
		);

		assert!(text.contains("Von: /Users/eltern/Fotos"), "{text}");
		assert!(text.contains("Nach: /Volumes/NAS/Fotos"), "{text}");
		assert!(text.contains("nichts gelöscht"), "{text}");
		assert!(!text.contains("ersetzt"), "{text}");
		assert_eq!(German.confirm_title(39), "39 Dateien ins Ziel kopieren?");
	}

	#[test]
	fn the_confirmation_warns_about_files_that_get_replaced() {
		let text = German.confirm_detail(Path::new("/a"), Path::new("/b"), 2);

		assert!(text.contains("2 Dateien im Ziel werden ersetzt"), "{text}");
	}

	#[test]
	fn results_are_summed_up_in_a_sentence() {
		assert_eq!(German.copied(39, 1_300_000_000), "39 Dateien kopiert (1,3 GB)");
		assert_eq!(German.not_copied(3), "3 Dateien konnten nicht kopiert werden:");
		assert_eq!(German.more(1_200), "und 1.200 weitere");
	}

	#[test]
	fn unreadable_items_have_a_singular_and_a_plural() {
		let (one, several) = (German.unreadable(1), German.unreadable(4));

		assert!(one.starts_with("1 Ordner oder Datei konnte nicht"), "{one}");
		assert!(several.starts_with("4 Ordner oder Dateien"), "{several}");
	}

	#[test]
	fn a_path_in_the_source_is_named_relative_to_it() {
		let error = Error::Read {
			path: PathBuf::from("/Volumes/Fotos1/2016/Privat"),
			source: io::ErrorKind::PermissionDenied.into(),
		};

		assert_eq!(
			German.describe(&error, Folders::chosen()),
			"„2016/Privat“ (Quelle) konnte nicht gelesen werden. Keine \
			 Berechtigung."
		);
	}

	#[test]
	fn a_path_in_the_target_is_named_relative_to_it() {
		let error = Error::Write {
			path: PathBuf::from("/Volumes/Familie/Fotos1_M/2019/a.jpg"),
			source: io::ErrorKind::StorageFull.into(),
		};

		assert_eq!(
			German.describe(&error, Folders::chosen()),
			"„2019/a.jpg“ (Ziel) konnte nicht geschrieben werden. Kein \
			 Speicherplatz mehr frei."
		);
	}

	#[test]
	fn a_path_outside_both_folders_is_shown_in_full() {
		let error = Error::Read {
			path: PathBuf::from("/Volumes/Anderes/a.jpg"),
			source: io::ErrorKind::NotFound.into(),
		};

		let text = German.describe(&error, Folders::chosen());

		assert!(text.starts_with("„/Volumes/Anderes/a.jpg“ konnte"), "{text}");
	}

	#[test]
	fn a_chosen_folder_itself_is_shown_in_full() {
		let error = Error::FolderUnavailable {
			path: PathBuf::from("/Volumes/Fotos1"),
		};

		let text = German.describe(&error, Folders::chosen());

		assert!(text.contains("„/Volumes/Fotos1“"), "{text}");
	}

	#[test]
	fn an_unknown_reason_still_shows_the_system_message() {
		let text = German.describe_plain(&Error::Read {
			path: PathBuf::from("/Fotos/a.jpg"),
			source: io::Error::other("english detail"),
		});

		assert!(text.ends_with("Unerwarteter Fehler: english detail."), "{text}");
	}

	#[test]
	fn an_update_problem_names_what_went_wrong() {
		let unwritable = UpdateError::Write {
			source: Arc::new(io::ErrorKind::PermissionDenied.into()),
		};
		let tool = UpdateError::Tool { tool: "ditto" };

		assert_eq!(
			German.describe_update(&unwritable),
			"Die App konnte nicht ersetzt werden. Keine Berechtigung."
		);
		assert!(German.describe_update(&tool).contains("ditto"));
	}
}
