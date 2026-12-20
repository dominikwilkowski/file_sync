//! Every word the user reads, in German. Nothing outside this module
//! contains user-facing text, and nothing in here decides behaviour.

use std::{io, path::Path, time::Duration};

use crate::engine::{Change, Error, Side};

/// The two folders the user chose. Paths below them are shown relative to
/// them, the way the user thinks of them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Folders<'a> {
	pub source: Option<&'a Path>,
	pub target: Option<&'a Path>,
}

/// The German wording of the app.
pub struct German;

impl German {
	pub const NO_FOLDER: &str = "Kein Ordner gewählt";
	pub const CHOOSE_FOLDER: &str = "Ordner wählen";
	pub const CHANGE_FOLDER: &str = "Ändern";
	pub const NOT_CONNECTED: &str = "Laufwerk nicht verbunden";

	pub const COMPARE: &str = "Vergleichen";
	pub const COMPARE_AGAIN: &str = "Erneut vergleichen";
	pub const COMPARE_THOROUGHLY: &str = "Gründlich prüfen";
	pub const CANCEL: &str = "Abbrechen";
	pub const COPY: &str = "Kopieren";

	pub const HINT_CHOOSE_BOTH: &str = "Bitte zuerst beide Ordner wählen.";
	pub const HINT_CONNECT: &str = "Bitte zuerst das Laufwerk verbinden. \
		Danach geht es hier von selbst weiter.";
	pub const HINT_MODES: &str = "„Vergleichen“ prüft Name, Größe und Datum \
		jeder Datei. „Gründlich prüfen“ liest zusätzlich jede Datei vollständig \
		und dauert bei großen Ordnern mehrere Stunden.";

	pub const SCANNING: &str = "Ordner werden gelesen";
	pub const VERIFYING: &str = "Dateien werden gründlich geprüft";
	pub const COPYING: &str = "Dateien werden kopiert";

	pub const IDENTICAL: &str = "Gleich";
	pub const ALL_IDENTICAL: &str = "Alles gleich";
	pub const ALL_IDENTICAL_DETAIL: &str =
		"Beide Ordner enthalten dieselben Dateien.";
	pub const NOTHING_MISSING: &str = "Im Ziel fehlt nichts";
	pub const NOTHING_MISSING_DETAIL: &str = "Alle Dateien der Quelle sind im \
		Ziel vorhanden. Das Ziel enthält zusätzliche Dateien, die unverändert \
		bleiben.";
	pub const FAILED: &str = "Das hat nicht geklappt";
	pub const IDENTICAL_STATUS: &str = "Gleich: nichts zu tun";
	pub const NOTHING_DELETED: &str = "Im Ziel wurde nichts gelöscht.";
	pub const QUIT: &str = "Beenden";

	/// A whole number with German thousands separators: `12.431`.
	pub fn count(number: usize) -> String {
		let digits = number.to_string();
		let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
		for (index, digit) in digits.chars().enumerate() {
			if index > 0 && (digits.len() - index).is_multiple_of(3) {
				grouped.push('.');
			}
			grouped.push(digit);
		}
		grouped
	}

	/// A file size the way Finder shows it: `512 KB`, `4,2 MB`, `1,3 GB`.
	pub fn size(bytes: u64) -> String {
		const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
		match bytes {
			1 => return "1 Byte".into(),
			0..1_000 => return format!("{bytes} Bytes"),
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
			if shown < 1_000.0 || unit == UNITS.len() - 1 {
				let number = if whole {
					format!("{shown:.0}")
				} else {
					format!("{shown:.1}").replace('.', ",")
				};
				return format!("{number} {}", UNITS[unit]);
			}
			value /= 1_000.0;
			unit += 1;
		}
	}

	/// `1 Datei`, `12.431 Dateien`.
	pub fn files(number: usize) -> String {
		match number {
			1 => "1 Datei".into(),
			_ => format!("{} Dateien", Self::count(number)),
		}
	}

	/// The name of a side: `Quelle` or `Ziel`.
	pub fn side(side: Side) -> &'static str {
		match side {
			Side::Source => "Quelle",
			Side::Target => "Ziel",
		}
	}

	/// What happens to a side: it is read, or it is written to.
	pub fn role(side: Side) -> &'static str {
		match side {
			Side::Source => "wird nur gelesen",
			Side::Target => "hier wird geschrieben",
		}
	}

	/// A folder relative to the chosen one; the chosen one itself has a name.
	pub fn folder(folder: &str) -> &str {
		if folder.is_empty() {
			"Hauptordner"
		} else {
			folder
		}
	}

	/// `12.431 Dateien gefunden`.
	pub fn found(files: usize) -> String {
		format!("{} gefunden", Self::files(files))
	}

	/// `Quelle: 2019/Urlaub`.
	pub fn scanning(side: Side, folder: &str) -> String {
		format!("{}: {}", Self::side(side), Self::folder(folder))
	}

	/// `Ordner: 2019/Urlaub`.
	pub fn current_folder(folder: &str) -> String {
		format!("Ordner: {}", Self::folder(folder))
	}

	/// `1.204 von 12.470 Dateien geprüft`.
	pub fn verified(done: usize, total: usize) -> String {
		format!("{} von {} geprüft", Self::count(done), Self::files(total))
	}

	/// `12 von 39 Dateien kopiert (410 MB von 1,3 GB)`.
	pub fn copied_so_far(
		done: usize,
		total: usize,
		bytes_done: u64,
		bytes_total: u64,
	) -> String {
		format!(
			"{} von {} kopiert ({} von {})",
			Self::count(done),
			Self::files(total),
			Self::size(bytes_done),
			Self::size(bytes_total)
		)
	}

	/// The name of a group of differences.
	pub fn change(change: Change) -> &'static str {
		match change {
			Change::MissingInTarget => "Fehlt im Ziel",
			Change::Different => "Unterschiedlich",
			Change::OnlyInTarget => "Nur im Ziel",
		}
	}

	/// What a sync does with files of a group.
	pub fn effect(change: Change) -> &'static str {
		match change {
			Change::MissingInTarget => "wird ins Ziel kopiert",
			Change::Different => "wird im Ziel ersetzt",
			Change::OnlyInTarget => "bleibt unverändert",
		}
	}

	/// What a status icon stands for, shown when the pointer rests on it.
	pub fn status(change: Change) -> String {
		format!("{}: {}", Self::change(change), Self::effect(change))
	}

	/// The label of the button that starts copying.
	pub fn copy_button(files: usize, bytes: u64) -> String {
		format!("{} kopieren ({})", Self::files(files), Self::size(bytes))
	}

	/// The question asked before anything is written.
	pub fn confirm_title(files: usize) -> String {
		format!("{} ins Ziel kopieren?", Self::files(files))
	}

	/// The small print of that question: from where, to where, and what
	/// happens to files that are already there.
	pub fn confirm_detail(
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
				Self::files(replaced)
			);
		}
		detail + "Im Ziel wird nichts gelöscht."
	}

	/// `39 Dateien kopiert (1,3 GB)`.
	pub fn copied(files: usize, bytes: u64) -> String {
		format!("{} kopiert ({})", Self::files(files), Self::size(bytes))
	}

	/// The heading above the files a sync could not copy.
	pub fn not_copied(files: usize) -> String {
		format!("{} konnten nicht kopiert werden:", Self::files(files))
	}

	/// The note about files and folders a comparison could not read.
	pub fn unreadable(number: usize) -> String {
		match number {
			1 => "1 Ordner oder Datei konnte nicht gelesen werden und fehlt im \
				Ergebnis."
				.into(),
			_ => format!(
				"{} Ordner oder Dateien konnten nicht gelesen werden und fehlen \
				 im Ergebnis.",
				Self::count(number)
			),
		}
	}

	/// `und 12 weitere`.
	pub fn more(number: usize) -> String {
		format!("und {} weitere", Self::count(number))
	}

	/// `412.000 von etwa 537.464 Dateien gelesen`, when the last comparison
	/// tells roughly how many to expect.
	pub fn found_of(found: usize, expected: usize) -> String {
		format!("{} von etwa {} gelesen", Self::count(found), Self::files(expected))
	}

	/// `noch etwa 4 Minuten`.
	pub fn remaining(time: Duration) -> String {
		let minutes = time.as_secs().div_ceil(60);
		match minutes {
			0 => "noch weniger als eine Minute".into(),
			_ if time.as_secs() < 60 => "noch weniger als eine Minute".into(),
			1 => "noch etwa 1 Minute".into(),
			2..90 => format!("noch etwa {minutes} Minuten"),
			_ => format!("noch etwa {} Stunden", (minutes + 30) / 60),
		}
	}

	/// `ganzer Ordner, 1.234 Dateien`.
	pub fn whole_folder(files: usize) -> String {
		format!("ganzer Ordner, {}", Self::files(files))
	}

	/// A path the way the user thinks of it: relative to the folder it lies
	/// in, with that folder's name, or in full when it lies in neither.
	fn place(path: &Path, folders: Folders) -> String {
		let inside = |side: Side, folder: Option<&Path>| {
			let relative = path.strip_prefix(folder?).ok()?;
			(!relative.as_os_str().is_empty())
				.then(|| format!("„{}“ ({})", relative.display(), Self::side(side)))
		};
		inside(Side::Source, folders.source)
			.or_else(|| inside(Side::Target, folders.target))
			.unwrap_or_else(|| format!("„{}“", path.display()))
	}

	/// Turns an engine error into a sentence for the user. Paths inside one
	/// of the two folders are named relative to it.
	pub fn describe(error: &Error, folders: Folders) -> String {
		match error {
			Error::FolderUnavailable { path } => format!(
				"Der Ordner „{}“ ist nicht erreichbar. Ist das Laufwerk verbunden?",
				path.display()
			),
			Error::SameFolder => "Quelle und Ziel sind derselbe Ordner. Bitte \
				zwei verschiedene Ordner wählen."
				.into(),
			Error::NestedFolders => "Ein Ordner liegt im anderen. Bitte zwei \
				getrennte Ordner wählen."
				.into(),
			Error::Read { path, source } => format!(
				"{} konnte nicht gelesen werden. {}",
				Self::place(path, folders),
				Self::reason(source)
			),
			Error::Write { path, source } => format!(
				"{} konnte nicht geschrieben werden. {}",
				Self::place(path, folders),
				Self::reason(source)
			),
			Error::Cancelled => "Der Vorgang wurde abgebrochen.".into(),
		}
	}

	/// Why the operating system refused, in words a non-technical reader
	/// knows.
	fn reason(error: &io::Error) -> String {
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
}

#[cfg(test)]
mod tests {
	use std::path::PathBuf;

	use super::*;

	impl German {
		/// Describes an error when no folders are chosen.
		fn describe_plain(error: &Error) -> String {
			Self::describe(error, Folders::default())
		}

		fn describe_io(kind: io::ErrorKind) -> String {
			Self::describe_plain(&Error::Read {
				path: PathBuf::from("/Fotos/a.jpg"),
				source: io::Error::new(kind, "english detail"),
			})
		}
	}

	#[test]
	fn counts_get_a_dot_every_three_digits() {
		assert_eq!(German::count(0), "0");
		assert_eq!(German::count(999), "999");
		assert_eq!(German::count(1_000), "1.000");
		assert_eq!(German::count(12_431), "12.431");
		assert_eq!(German::count(1_234_567), "1.234.567");
	}

	#[test]
	fn sizes_use_decimal_units_and_a_comma() {
		assert_eq!(German::size(0), "0 Bytes");
		assert_eq!(German::size(1), "1 Byte");
		assert_eq!(German::size(999), "999 Bytes");
		assert_eq!(German::size(1_000), "1 KB");
		assert_eq!(German::size(512_400), "512 KB");
		assert_eq!(German::size(4_200_000), "4,2 MB");
		assert_eq!(German::size(1_300_000_000), "1,3 GB");
		assert_eq!(German::size(2_000_000_000_000), "2,0 TB");
	}

	#[test]
	fn sizes_of_a_hundred_and_more_drop_the_decimal() {
		assert_eq!(German::size(99_940_000), "99,9 MB");
		assert_eq!(German::size(99_960_000), "100 MB");
		assert_eq!(German::size(410_000_000), "410 MB");
	}

	#[test]
	fn sizes_never_round_up_into_a_four_digit_number() {
		assert_eq!(German::size(999_999), "1,0 MB");
		assert_eq!(German::size(999_960_000), "1,0 GB");
	}

	#[test]
	fn one_file_is_singular() {
		assert_eq!(German::files(1), "1 Datei");
		assert_eq!(German::files(0), "0 Dateien");
		assert_eq!(German::files(12_431), "12.431 Dateien");
	}

	#[test]
	fn the_two_sides_say_which_is_read_and_which_is_written() {
		assert_eq!(German::side(Side::Source), "Quelle");
		assert_eq!(German::side(Side::Target), "Ziel");
		assert!(German::role(Side::Source).contains("gelesen"));
		assert!(German::role(Side::Target).contains("geschrieben"));
	}

	#[test]
	fn the_chosen_folder_itself_has_a_name() {
		assert_eq!(German::folder(""), "Hauptordner");
		assert_eq!(German::folder("2019/Urlaub"), "2019/Urlaub");
		assert_eq!(German::scanning(Side::Target, ""), "Ziel: Hauptordner");
		assert_eq!(
			German::scanning(Side::Source, "2019/Urlaub"),
			"Quelle: 2019/Urlaub"
		);
		assert_eq!(German::current_folder("2019"), "Ordner: 2019");
	}

	#[test]
	fn progress_is_told_in_whole_sentences() {
		assert_eq!(German::found(12_431), "12.431 Dateien gefunden");
		assert_eq!(
			German::verified(1_204, 12_470),
			"1.204 von 12.470 Dateien geprüft"
		);
		assert_eq!(
			German::copied_so_far(12, 39, 410_000_000, 1_300_000_000),
			"12 von 39 Dateien kopiert (410 MB von 1,3 GB)"
		);
	}

	#[test]
	fn every_group_has_a_name_and_says_what_a_sync_does_with_it() {
		assert_eq!(German::change(Change::MissingInTarget), "Fehlt im Ziel");
		assert_eq!(German::change(Change::Different), "Unterschiedlich");
		assert_eq!(German::change(Change::OnlyInTarget), "Nur im Ziel");
		assert_eq!(
			German::effect(Change::MissingInTarget),
			"wird ins Ziel kopiert"
		);
		assert_eq!(German::effect(Change::Different), "wird im Ziel ersetzt");
		assert_eq!(German::effect(Change::OnlyInTarget), "bleibt unverändert");
	}

	#[test]
	fn a_status_is_explained_by_its_name_and_what_a_sync_does() {
		assert_eq!(
			German::status(Change::MissingInTarget),
			"Fehlt im Ziel: wird ins Ziel kopiert"
		);
		assert_eq!(
			German::status(Change::Different),
			"Unterschiedlich: wird im Ziel ersetzt"
		);
		assert_eq!(
			German::status(Change::OnlyInTarget),
			"Nur im Ziel: bleibt unverändert"
		);
		assert_eq!(German::IDENTICAL_STATUS, "Gleich: nichts zu tun");
	}

	#[test]
	fn the_copy_button_says_how_much_is_copied() {
		assert_eq!(
			German::copy_button(39, 1_300_000_000),
			"39 Dateien kopieren (1,3 GB)"
		);
		assert_eq!(German::copy_button(1, 4_200_000), "1 Datei kopieren (4,2 MB)");
	}

	#[test]
	fn the_confirmation_names_both_folders_and_promises_no_deletion() {
		let text = German::confirm_detail(
			Path::new("/Users/eltern/Fotos"),
			Path::new("/Volumes/NAS/Fotos"),
			0,
		);

		assert!(text.contains("Von: /Users/eltern/Fotos"), "{text}");
		assert!(text.contains("Nach: /Volumes/NAS/Fotos"), "{text}");
		assert!(text.contains("nichts gelöscht"), "{text}");
		assert!(!text.contains("ersetzt"), "{text}");
		assert_eq!(German::confirm_title(39), "39 Dateien ins Ziel kopieren?");
	}

	#[test]
	fn the_confirmation_warns_about_files_that_get_replaced() {
		let text = German::confirm_detail(Path::new("/a"), Path::new("/b"), 2);

		assert!(text.contains("2 Dateien im Ziel werden ersetzt"), "{text}");
	}

	#[test]
	fn results_are_summed_up_in_a_sentence() {
		assert_eq!(
			German::copied(39, 1_300_000_000),
			"39 Dateien kopiert (1,3 GB)"
		);
		assert_eq!(
			German::not_copied(3),
			"3 Dateien konnten nicht kopiert werden:"
		);
		assert_eq!(German::more(12), "und 12 weitere");
		assert!(German::unreadable(4).contains("4 Ordner oder Dateien"));
		assert!(German::unreadable(4).contains("nicht gelesen"));
	}

	#[test]
	fn a_single_unreadable_item_is_singular() {
		let text = German::unreadable(1);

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

		let text = German::describe(&error, Folders::chosen());

		assert!(text.starts_with("„2016/Privat“ (Quelle) konnte"), "{text}");
		assert!(!text.contains("/Volumes"), "{text}");
	}

	#[test]
	fn a_path_in_the_target_is_named_relative_to_it() {
		let error = Error::Write {
			path: PathBuf::from("/Volumes/Familie/Fotos1_M/2019/a.jpg"),
			source: io::ErrorKind::StorageFull.into(),
		};

		let text = German::describe(&error, Folders::chosen());

		assert!(text.starts_with("„2019/a.jpg“ (Ziel) konnte"), "{text}");
	}

	#[test]
	fn a_path_outside_both_folders_is_shown_in_full() {
		let error = Error::Read {
			path: PathBuf::from("/Volumes/Anderes/a.jpg"),
			source: io::ErrorKind::NotFound.into(),
		};

		let text = German::describe(&error, Folders::chosen());

		assert!(text.starts_with("„/Volumes/Anderes/a.jpg“ konnte"), "{text}");
	}

	#[test]
	fn a_chosen_folder_itself_is_shown_in_full() {
		let error = Error::FolderUnavailable {
			path: PathBuf::from("/Volumes/Fotos1"),
		};

		let text = German::describe(&error, Folders::chosen());

		assert!(text.contains("„/Volumes/Fotos1“"), "{text}");
	}

	#[test]
	fn a_scan_counts_towards_the_number_seen_last_time() {
		assert_eq!(
			German::found_of(412_000, 537_464),
			"412.000 von etwa 537.464 Dateien gelesen"
		);
	}

	#[test]
	fn time_remaining_is_given_in_round_minutes_or_hours() {
		let seconds = Duration::from_secs;

		assert_eq!(German::remaining(seconds(20)), "noch weniger als eine Minute");
		assert_eq!(German::remaining(seconds(60)), "noch etwa 1 Minute");
		assert_eq!(German::remaining(seconds(200)), "noch etwa 4 Minuten");
		assert_eq!(German::remaining(seconds(89 * 60)), "noch etwa 89 Minuten");
		assert_eq!(German::remaining(seconds(60 * 60)), "noch etwa 60 Minuten");
		assert_eq!(German::remaining(seconds(100 * 60)), "noch etwa 2 Stunden");
		assert_eq!(German::remaining(seconds(5 * 3600)), "noch etwa 5 Stunden");
	}

	#[test]
	fn a_whole_folder_says_how_many_files_it_holds() {
		assert_eq!(German::whole_folder(1_234), "ganzer Ordner, 1.234 Dateien");
		assert_eq!(German::whole_folder(1), "ganzer Ordner, 1 Datei");
	}

	#[test]
	fn an_unavailable_folder_is_named_and_points_at_the_drive() {
		let text = German::describe_plain(&Error::FolderUnavailable {
			path: PathBuf::from("/Volumes/NAS/Fotos"),
		});

		assert!(text.contains("/Volumes/NAS/Fotos"), "{text}");
		assert!(text.contains("nicht erreichbar"), "{text}");
		assert!(text.contains("Laufwerk"), "{text}");
	}

	#[test]
	fn overlapping_folders_ask_for_two_separate_ones() {
		assert!(
			German::describe_plain(&Error::SameFolder).contains("derselbe Ordner")
		);
		assert!(
			German::describe_plain(&Error::NestedFolders)
				.contains("liegt im anderen")
		);
	}

	#[test]
	fn a_read_error_names_the_file_and_the_reason() {
		let text = German::describe_io(io::ErrorKind::PermissionDenied);

		assert!(text.contains("/Fotos/a.jpg"), "{text}");
		assert!(text.contains("nicht gelesen"), "{text}");
		assert!(text.contains("Keine Berechtigung"), "{text}");
	}

	#[test]
	fn a_write_error_names_the_file_and_the_reason() {
		let text = German::describe_plain(&Error::Write {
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
			assert!(German::describe_io(kind).contains("Verbindung"), "{kind:?}");
		}
	}

	#[test]
	fn an_unknown_reason_still_shows_the_system_message() {
		assert!(
			German::describe_io(io::ErrorKind::Other).contains("english detail")
		);
	}

	#[test]
	fn cancelling_is_described_without_alarm() {
		assert!(German::describe_plain(&Error::Cancelled).contains("abgebrochen"));
	}
}
