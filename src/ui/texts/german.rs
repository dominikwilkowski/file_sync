use std::{io, path::Path, time::Duration};

use super::{Folders, Language, Numbers};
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

	fn no_folder(&self) -> &'static str {
		"Kein Ordner gewählt"
	}

	fn choose_folder(&self) -> &'static str {
		"Ordner wählen"
	}

	fn change_folder(&self) -> &'static str {
		"Ändern"
	}

	fn not_connected(&self) -> &'static str {
		"Laufwerk nicht verbunden"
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

	fn top_folder(&self) -> &'static str {
		"Hauptordner"
	}

	fn compare(&self) -> &'static str {
		"Vergleichen"
	}

	fn compare_again(&self) -> &'static str {
		"Erneut vergleichen"
	}

	fn compare_thoroughly(&self) -> &'static str {
		"Gründlich prüfen"
	}

	fn cancel(&self) -> &'static str {
		"Abbrechen"
	}

	fn copy(&self) -> &'static str {
		"Kopieren"
	}

	fn quit(&self) -> &'static str {
		"Beenden"
	}

	fn copy_button(&self, files: usize, bytes: u64) -> String {
		format!("{} kopieren ({})", self.files(files), self.size(bytes))
	}

	fn hint_choose_both(&self) -> &'static str {
		"Bitte zuerst beide Ordner wählen."
	}

	fn hint_connect(&self) -> &'static str {
		"Bitte zuerst das Laufwerk verbinden. Danach geht es hier von selbst \
		 weiter."
	}

	fn hint_modes(&self) -> &'static str {
		"„Vergleichen“ prüft Name, Größe und Datum jeder Datei. „Gründlich \
		 prüfen“ liest zusätzlich jede Datei vollständig und dauert bei großen \
		 Ordnern mehrere Stunden."
	}

	fn reading_folders(&self) -> &'static str {
		"Ordner werden gelesen"
	}

	fn checking_files(&self) -> &'static str {
		"Dateien werden gründlich geprüft"
	}

	fn copying_files(&self) -> &'static str {
		"Dateien werden kopiert"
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

	fn remaining(&self, time: Duration) -> String {
		let minutes = time.as_secs().div_ceil(60);
		match minutes {
			_ if time.as_secs() < 60 => "noch weniger als eine Minute".into(),
			1 => "noch etwa 1 Minute".into(),
			2..90 => format!("noch etwa {minutes} Minuten"),
			_ => format!("noch etwa {} Stunden", (minutes + 30) / 60),
		}
	}

	fn identical(&self) -> &'static str {
		"Gleich"
	}

	fn identical_status(&self) -> &'static str {
		"Gleich: nichts zu tun"
	}

	fn all_identical(&self) -> &'static str {
		"Alles gleich"
	}

	fn all_identical_detail(&self) -> &'static str {
		"Beide Ordner enthalten dieselben Dateien."
	}

	fn nothing_missing(&self) -> &'static str {
		"Im Ziel fehlt nichts"
	}

	fn nothing_missing_detail(&self) -> &'static str {
		"Alle Dateien der Quelle sind im Ziel vorhanden. Das Ziel enthält \
		 zusätzliche Dateien, die unverändert bleiben."
	}

	fn files(&self, number: usize) -> String {
		match number {
			1 => "1 Datei".into(),
			_ => format!("{} Dateien", self.count(number)),
		}
	}

	fn change(&self, change: Change) -> &'static str {
		match change {
			Change::MissingInTarget => "Fehlt im Ziel",
			Change::Different => "Unterschiedlich",
			Change::OnlyInTarget => "Nur im Ziel",
		}
	}

	fn effect(&self, change: Change) -> &'static str {
		match change {
			Change::MissingInTarget => "wird ins Ziel kopiert",
			Change::Different => "wird im Ziel ersetzt",
			Change::OnlyInTarget => "bleibt unverändert",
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

	fn nothing_deleted(&self) -> &'static str {
		"Im Ziel wurde nichts gelöscht."
	}

	fn not_copied(&self, files: usize) -> String {
		format!("{} konnten nicht kopiert werden:", self.files(files))
	}

	fn failed(&self) -> &'static str {
		"Das hat nicht geklappt"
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
				self.reason(source)
			),
			Error::Write { path, source } => format!(
				"{} konnte nicht geschrieben werden. {}",
				self.place(path, folders),
				self.reason(source)
			),
			Error::Cancelled => "Der Vorgang wurde abgebrochen.".into(),
		}
	}

	fn reason(&self, error: &io::Error) -> String {
		use io::ErrorKind::*;
		match error.kind() {
			PermissionDenied => "Keine Berechtigung.".into(),
			NotFound => "Die Datei ist nicht mehr vorhanden.".into(),
			StorageFull | QuotaExceeded => "Kein Speicherplatz mehr frei.".into(),
			ReadOnlyFilesystem => "Das Laufwerk ist schreibgeschützt.".into(),
			InvalidFilename => {
				"Der Dateiname ist auf diesem Laufwerk nicht erlaubt.".into()
			},
			TimedOut | NotConnected | ConnectionReset | ConnectionAborted
			| NetworkDown | NetworkUnreachable | HostUnreachable | BrokenPipe => {
				"Die Verbindung zum Laufwerk wurde unterbrochen.".into()
			},
			_ => format!("Unerwarteter Fehler: {error}."),
		}
	}

	fn about(&self, app: &str) -> String {
		format!("Über {app}")
	}

	fn version(&self, version: Version) -> String {
		format!("Version {version}")
	}

	fn check_for_updates(&self) -> &'static str {
		"Nach Updates suchen"
	}

	fn checking_for_updates(&self) -> &'static str {
		"Suche nach Updates …"
	}

	fn up_to_date(&self) -> &'static str {
		"Das ist die neueste Version."
	}

	fn update_available(&self, version: Version) -> String {
		format!("Version {version} ist verfügbar")
	}

	fn update_now(&self) -> &'static str {
		"Aktualisieren"
	}

	fn download_update(&self) -> &'static str {
		"Herunterladen"
	}

	fn update_later(&self) -> &'static str {
		"Später"
	}

	fn installing_update(&self, version: Version) -> String {
		format!("Version {version} wird installiert …")
	}

	fn update_waits(&self) -> &'static str {
		"Erst möglich, wenn der laufende Vorgang fertig ist."
	}

	fn update_failed(&self) -> &'static str {
		"Das Update hat nicht geklappt"
	}

	fn try_again(&self) -> &'static str {
		"Erneut versuchen"
	}

	fn describe_update(&self, error: &UpdateError) -> String {
		match error {
			UpdateError::Unreachable(_) => {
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
			UpdateError::Write { source, .. } => {
				format!("Die App konnte nicht ersetzt werden. {}", self.reason(source))
			},
			UpdateError::Tool { tool } => {
				format!("Ein Schritt der Installation ist fehlgeschlagen ({tool}).")
			},
		}
	}
}

#[cfg(test)]
mod tests {
	use std::path::PathBuf;

	use super::*;

	impl German {
		/// Describes an error when no folders are chosen.
		fn describe_plain(&self, error: &Error) -> String {
			self.describe(error, Folders::default())
		}

		fn describe_io(&self, kind: io::ErrorKind) -> String {
			self.describe_plain(&Error::Read {
				path: PathBuf::from("/Fotos/a.jpg"),
				source: io::Error::new(kind, "english detail"),
			})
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
	fn the_two_sides_say_which_is_read_and_which_is_written() {
		assert_eq!(German.side(Side::Source), "Quelle");
		assert_eq!(German.side(Side::Target), "Ziel");
		assert!(German.role(Side::Source).contains("gelesen"));
		assert!(German.role(Side::Target).contains("geschrieben"));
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
		assert_eq!(German.current_folder("2019"), "Ordner: 2019");
	}

	#[test]
	fn progress_is_told_in_whole_sentences() {
		assert_eq!(German.found(12_431), "12.431 Dateien gefunden");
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
	fn every_group_has_a_name_and_says_what_a_sync_does_with_it() {
		assert_eq!(German.change(Change::MissingInTarget), "Fehlt im Ziel");
		assert_eq!(German.change(Change::Different), "Unterschiedlich");
		assert_eq!(German.change(Change::OnlyInTarget), "Nur im Ziel");
		assert_eq!(German.effect(Change::MissingInTarget), "wird ins Ziel kopiert");
		assert_eq!(German.effect(Change::Different), "wird im Ziel ersetzt");
		assert_eq!(German.effect(Change::OnlyInTarget), "bleibt unverändert");
	}

	#[test]
	fn a_status_is_explained_by_its_name_and_what_a_sync_does() {
		assert_eq!(
			German.status(Change::MissingInTarget),
			"Fehlt im Ziel: wird ins Ziel kopiert"
		);
		assert_eq!(
			German.status(Change::Different),
			"Unterschiedlich: wird im Ziel ersetzt"
		);
		assert_eq!(
			German.status(Change::OnlyInTarget),
			"Nur im Ziel: bleibt unverändert"
		);
		assert_eq!(German.identical_status(), "Gleich: nichts zu tun");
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
		assert_eq!(German.more(12), "und 12 weitere");
		assert!(German.unreadable(4).contains("4 Ordner oder Dateien"));
		assert!(German.unreadable(4).contains("nicht gelesen"));
	}

	#[test]
	fn a_single_unreadable_item_is_singular() {
		let text = German.unreadable(1);

		assert!(text.starts_with("1 Ordner oder Datei konnte nicht"), "{text}");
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
	fn a_path_in_the_source_is_named_relative_to_it() {
		let error = Error::Read {
			path: PathBuf::from("/Volumes/Fotos1/2016/Privat"),
			source: io::ErrorKind::PermissionDenied.into(),
		};

		let text = German.describe(&error, Folders::chosen());

		assert!(text.starts_with("„2016/Privat“ (Quelle) konnte"), "{text}");
		assert!(!text.contains("/Volumes"), "{text}");
	}

	#[test]
	fn a_path_in_the_target_is_named_relative_to_it() {
		let error = Error::Write {
			path: PathBuf::from("/Volumes/Familie/Fotos1_M/2019/a.jpg"),
			source: io::ErrorKind::StorageFull.into(),
		};

		let text = German.describe(&error, Folders::chosen());

		assert!(text.starts_with("„2019/a.jpg“ (Ziel) konnte"), "{text}");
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
	fn a_scan_counts_towards_the_number_seen_last_time() {
		assert_eq!(
			German.found_of(412_000, 537_464),
			"412.000 von etwa 537.464 Dateien gelesen"
		);
	}

	#[test]
	fn time_remaining_is_given_in_round_minutes_or_hours() {
		let seconds = Duration::from_secs;

		assert_eq!(German.remaining(seconds(20)), "noch weniger als eine Minute");
		assert_eq!(German.remaining(seconds(60)), "noch etwa 1 Minute");
		assert_eq!(German.remaining(seconds(200)), "noch etwa 4 Minuten");
		assert_eq!(German.remaining(seconds(89 * 60)), "noch etwa 89 Minuten");
		assert_eq!(German.remaining(seconds(60 * 60)), "noch etwa 60 Minuten");
		assert_eq!(German.remaining(seconds(100 * 60)), "noch etwa 2 Stunden");
		assert_eq!(German.remaining(seconds(5 * 3600)), "noch etwa 5 Stunden");
	}

	#[test]
	fn a_whole_folder_says_how_many_files_it_holds() {
		assert_eq!(German.whole_folder(1_234), "ganzer Ordner, 1.234 Dateien");
		assert_eq!(German.whole_folder(1), "ganzer Ordner, 1 Datei");
	}

	#[test]
	fn an_unavailable_folder_is_named_and_points_at_the_drive() {
		let text = German.describe_plain(&Error::FolderUnavailable {
			path: PathBuf::from("/Volumes/NAS/Fotos"),
		});

		assert!(text.contains("/Volumes/NAS/Fotos"), "{text}");
		assert!(text.contains("nicht erreichbar"), "{text}");
		assert!(text.contains("Laufwerk"), "{text}");
	}

	#[test]
	fn overlapping_folders_ask_for_two_separate_ones() {
		assert!(
			German.describe_plain(&Error::SameFolder).contains("derselbe Ordner")
		);
		assert!(
			German.describe_plain(&Error::NestedFolders).contains("liegt im anderen")
		);
	}

	#[test]
	fn a_read_error_names_the_file_and_the_reason() {
		let text = German.describe_io(io::ErrorKind::PermissionDenied);

		assert!(text.contains("/Fotos/a.jpg"), "{text}");
		assert!(text.contains("nicht gelesen"), "{text}");
		assert!(text.contains("Keine Berechtigung"), "{text}");
	}

	#[test]
	fn a_write_error_names_the_file_and_the_reason() {
		let text = German.describe_plain(&Error::Write {
			path: PathBuf::from("/Volumes/NAS/a.jpg"),
			source: io::Error::new(io::ErrorKind::StorageFull, "full"),
		});

		assert!(text.contains("/Volumes/NAS/a.jpg"), "{text}");
		assert!(text.contains("nicht geschrieben"), "{text}");
		assert!(text.contains("Kein Speicherplatz"), "{text}");
	}

	#[test]
	fn a_dropped_connection_is_explained_as_such() {
		for kind in [
			io::ErrorKind::TimedOut,
			io::ErrorKind::NotConnected,
			io::ErrorKind::NetworkDown,
		] {
			assert!(German.describe_io(kind).contains("Verbindung"), "{kind:?}");
		}
	}

	#[test]
	fn an_unknown_reason_still_shows_the_system_message() {
		assert!(
			German.describe_io(io::ErrorKind::Other).contains("english detail")
		);
	}

	#[test]
	fn cancelling_is_described_without_alarm() {
		assert!(German.describe_plain(&Error::Cancelled).contains("abgebrochen"));
	}

	#[test]
	fn the_about_window_is_worded_in_german() {
		assert_eq!(German.about("file_sync"), "Über file_sync");
		assert_eq!(German.version(Version::of(1, 2, 3)), "Version 1.2.3");
		assert_eq!(German.check_for_updates(), "Nach Updates suchen");
		assert_eq!(German.checking_for_updates(), "Suche nach Updates …");
		assert_eq!(German.up_to_date(), "Das ist die neueste Version.");
	}

	#[test]
	fn an_update_is_offered_in_german() {
		assert_eq!(
			German.update_available(Version::of(1, 2, 0)),
			"Version 1.2.0 ist verfügbar"
		);
		assert_eq!(German.update_now(), "Aktualisieren");
		assert_eq!(German.download_update(), "Herunterladen");
		assert_eq!(German.update_later(), "Später");
		assert_eq!(
			German.installing_update(Version::of(1, 2, 0)),
			"Version 1.2.0 wird installiert …"
		);
		assert!(German.update_waits().contains("laufende Vorgang"));
		assert_eq!(German.update_failed(), "Das Update hat nicht geklappt");
		assert_eq!(German.try_again(), "Erneut versuchen");
	}

	#[test]
	fn every_update_problem_is_explained() {
		let unreachable = UpdateError::Unreachable("dns".into());
		let unwritable = UpdateError::Write {
			path: PathBuf::from("/Applications/file_sync.app"),
			source: io::ErrorKind::PermissionDenied.into(),
		};
		let tool = UpdateError::Tool { tool: "ditto" };

		assert!(
			German.describe_update(&unreachable).contains("Internetverbindung")
		);
		assert!(
			German.describe_update(&UpdateError::BadResponse).contains("unerwartet")
		);
		assert!(
			German
				.describe_update(&UpdateError::NotInstallable)
				.contains("herunterladen")
		);
		assert!(
			German
				.describe_update(&UpdateError::Untrusted)
				.contains("nicht vom Herausgeber")
		);
		assert_eq!(
			German.describe_update(&unwritable),
			"Die App konnte nicht ersetzt werden. Keine Berechtigung."
		);
		assert!(German.describe_update(&tool).contains("ditto"));
	}
}
