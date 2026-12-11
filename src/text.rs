//! User interface text in English, Polish, German, French and Spanish, chosen from the
//! Windows display language. Any other language gets English.

use std::fmt::Display;
use std::sync::OnceLock;
use std::time::Duration;

use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Pl,
    De,
    Fr,
    Es,
}

/// The display language, read once.
pub fn lang() -> Lang {
    static LANG: OnceLock<Lang> = OnceLock::new();
    *LANG.get_or_init(|| {
        // SAFETY: no preconditions.
        let id = unsafe { GetUserDefaultUILanguage() };
        // The low 10 bits are the primary language.
        match id & 0x3FF {
            0x15 => Lang::Pl,
            0x07 => Lang::De,
            0x0C => Lang::Fr,
            0x0A => Lang::Es,
            _ => Lang::En,
        }
    })
}

macro_rules! texts {
    ($($name:ident => [$en:literal, $pl:literal, $de:literal, $fr:literal, $es:literal $(,)?],)*) => {
        /// A piece of interface text. `{}` marks where `trf` puts its arguments.
        #[derive(Debug, Clone, Copy)]
        pub enum Text {
            $($name,)*
        }

        impl Text {
            #[cfg(test)]
            const ALL: &[Text] = &[$(Text::$name,)*];

            /// The text in English, Polish, German, French and Spanish.
            fn strings(self) -> [&'static str; 5] {
                match self {
                    $(Text::$name => [$en, $pl, $de, $fr, $es],)*
                }
            }
        }
    };
}

texts! {
    // Settings window.
    Devices => ["Devices", "Urządzenia", "Geräte", "Appareils", "Dispositivos"],
    ColumnDevice => ["Device", "Urządzenie", "Gerät", "Appareil", "Dispositivo"],
    ColumnBattery => ["Battery", "Bateria", "Akku", "Batterie", "Batería"],
    ColumnStatus => ["Status", "Stan", "Status", "État", "Estado"],
    TrayShows => ["Tray shows", "W zasobniku", "Im Infobereich", "Affichage", "En la bandeja"],
    RefreshEvery => ["Refresh every", "Odświeżaj", "Aktualisieren", "Actualisation", "Actualizar"],
    LowAlertAt => [
        "Low battery alert at",
        "Ostrzegaj przy poziomie",
        "Warnung bei Akkustand",
        "Alerte batterie faible à",
        "Aviso de batería baja al",
    ],
    StartWithWindows => [
        "Start with Windows",
        "Uruchamiaj z systemem Windows",
        "Mit Windows starten",
        "Lancer avec Windows",
        "Iniciar con Windows",
    ],
    ShowKind => [
        "Show the device type in the tray icon",
        "Pokazuj typ urządzenia w ikonie w zasobniku",
        "Gerätetyp im Symbol im Infobereich anzeigen",
        "Afficher le type d'appareil dans l'icône",
        "Mostrar el tipo de dispositivo en el icono",
    ],
    CheckForUpdates => [
        "Check for updates",
        "Sprawdzaj aktualizacje",
        "Nach Updates suchen",
        "Rechercher les mises à jour",
        "Buscar actualizaciones",
    ],
    RefreshNow => ["Refresh now", "Odśwież teraz", "Jetzt aktualisieren", "Actualiser", "Actualizar ahora"],
    SaveDiagnostics => [
        "Save diagnostics",
        "Zapisz diagnostykę",
        "Diagnose speichern",
        "Diagnostic",
        "Guardar diagnóstico",
    ],
    OpenDataFolder => [
        "Open data folder",
        "Folder danych",
        "Datenordner öffnen",
        "Dossier de données",
        "Carpeta de datos",
    ],
    ExitBattray => ["Exit battray", "Zamknij battray", "battray beenden", "Quitter battray", "Salir de battray"],
    RunsInBackground => [
        "battray {} · closing keeps it in the tray",
        "battray {} · po zamknięciu działa w tle",
        "battray {} · läuft im Hintergrund weiter",
        "battray {} · continue en arrière-plan",
        "battray {} · sigue en segundo plano",
    ],
    UpdateFailedRetry => [
        "Update to {} failed, try again",
        "Nie udało się zaktualizować do {}",
        "Update auf {} fehlgeschlagen",
        "Échec de la mise à jour vers {}",
        "Error al actualizar a {}",
    ],
    DownloadingShort => ["Downloading…", "Pobieranie…", "Wird geladen…", "Téléchargement…", "Descargando…"],
    Unavailable => ["Unavailable", "Niedostępne", "Nicht verfügbar", "Indisponible", "No disponible"],
    Asleep => ["Asleep, last known", "Uśpione", "Im Ruhezustand", "En veille", "En reposo"],
    Charging => ["Charging", "Ładowanie", "Lädt", "En charge", "Cargando"],
    Full => ["Full", "Naładowane", "Voll", "Chargée", "Cargada"],
    NoHistory => [
        "No battery history yet",
        "Brak historii baterii",
        "Noch kein Akkuverlauf",
        "Pas encore d'historique",
        "Aún no hay historial",
    ],
    WeekAgo => ["7 days ago", "7 dni temu", "vor 7 Tagen", "il y a 7 jours", "hace 7 días"],
    Now => ["now", "teraz", "jetzt", "maintenant", "ahora"],
    InThreeDays => ["+3 days", "+3 dni", "+3 Tage", "+3 jours", "+3 días"],

    // Shared by the window and the tray menu.
    NoDevices => [
        "No supported devices found",
        "Nie znaleziono obsługiwanych urządzeń",
        "Keine unterstützten Geräte gefunden",
        "Aucun appareil compatible trouvé",
        "No se encontraron dispositivos compatibles",
    ],
    Searching => [
        "Searching for devices…",
        "Wyszukiwanie urządzeń…",
        "Geräte werden gesucht…",
        "Recherche d'appareils…",
        "Buscando dispositivos…",
    ],
    LowestBattery => [
        "Lowest battery",
        "Najniższy poziom baterii",
        "Niedrigster Akkustand",
        "Batterie la plus faible",
        "Batería más baja",
    ],
    EachDevice => [
        "Each device separately",
        "Każde urządzenie osobno",
        "Jedes Gerät einzeln",
        "Chaque appareil séparément",
        "Cada dispositivo por separado",
    ],
    OnlyDevice => ["Only {}", "Tylko {}", "Nur {}", "Uniquement {}", "Solo {}"],
    OnlyMissing => [
        "Only the selected device (not connected)",
        "Tylko wybrane urządzenie (niepodłączone)",
        "Nur das gewählte Gerät (nicht verbunden)",
        "Uniquement l'appareil choisi (non connecté)",
        "Solo el dispositivo elegido (no conectado)",
    ],
    Downloading => [
        "Downloading battray {}…",
        "Pobieranie battray {}…",
        "battray {} wird heruntergeladen…",
        "Téléchargement de battray {}…",
        "Descargando battray {}…",
    ],
    UpdateTo => ["Update to battray {}", "Aktualizuj do {}", "Auf {} aktualisieren", "Mettre à jour vers {}", "Actualizar a {}"],
    DownloadVersion => ["Download battray {}", "Pobierz battray {}", "{} herunterladen", "Télécharger {}", "Descargar battray {}"],
    Available => [
        "battray {} is available",
        "Dostępny jest battray {}",
        "battray {} ist verfügbar",
        "battray {} est disponible",
        "battray {} está disponible",
    ],

    // Tray menu.
    OpenBattray => ["Open battray", "Otwórz battray", "battray öffnen", "Ouvrir battray", "Abrir battray"],
    TrayDisplay => [
        "Tray display",
        "Wyświetlanie w zasobniku",
        "Anzeige im Infobereich",
        "Affichage dans la zone de notification",
        "Mostrar en la bandeja",
    ],
    RefreshInterval => [
        "Refresh interval",
        "Częstotliwość odświeżania",
        "Aktualisierungsintervall",
        "Fréquence d'actualisation",
        "Intervalo de actualización",
    ],
    LowAlerts => [
        "Low battery alerts (at {}%)",
        "Ostrzeżenia o słabej baterii (przy {}%)",
        "Warnungen bei niedrigem Akku (ab {}%)",
        "Alertes de batterie faible (à {}%)",
        "Avisos de batería baja (al {}%)",
    ],
    SaveDiagnosticsReport => [
        "Save diagnostics report",
        "Zapisz raport diagnostyczny",
        "Diagnosebericht speichern",
        "Enregistrer le rapport de diagnostic",
        "Guardar informe de diagnóstico",
    ],
    OpenDataFolderMenu => [
        "Open data folder",
        "Otwórz folder danych",
        "Datenordner öffnen",
        "Ouvrir le dossier de données",
        "Abrir carpeta de datos",
    ],
    Exit => ["Exit", "Zakończ", "Beenden", "Quitter", "Salir"],
    LineUnavailable => ["{}: unavailable", "{}: niedostępne", "{}: nicht verfügbar", "{}: indisponible", "{}: no disponible"],
    LineAsleep => [
        "{}: {}% (asleep, last known)",
        "{}: {}% (uśpione, ostatni odczyt)",
        "{}: {}% (im Ruhezustand, zuletzt bekannt)",
        "{}: {}% (en veille, dernière valeur)",
        "{}: {}% (en reposo, último valor)",
    ],
    LineCharging => ["{}: {}% (charging)", "{}: {}% (ładowanie)", "{}: {}% (lädt)", "{}: {}% (en charge)", "{}: {}% (cargando)"],
    LineFull => ["{}: {}% (full)", "{}: {}% (naładowane)", "{}: {}% (voll)", "{}: {}% (chargée)", "{}: {}% (cargada)"],

    // Notifications.
    ClickToUpdate => [
        "Click to update.",
        "Kliknij, aby zaktualizować.",
        "Zum Aktualisieren klicken.",
        "Cliquez pour mettre à jour.",
        "Haz clic para actualizar.",
    ],
    ClickToDownload => [
        "Click to open the download page.",
        "Kliknij, aby otworzyć stronę pobierania.",
        "Klicken, um die Downloadseite zu öffnen.",
        "Cliquez pour ouvrir la page de téléchargement.",
        "Haz clic para abrir la página de descarga.",
    ],
    UpdateFailed => [
        "Update failed",
        "Aktualizacja nie powiodła się",
        "Update fehlgeschlagen",
        "Échec de la mise à jour",
        "Error al actualizar",
    ],
    InstallFailed => [
        "battray {} could not be installed. Click to try again.",
        "Nie udało się zainstalować battray {}. Kliknij, aby spróbować ponownie.",
        "battray {} konnte nicht installiert werden. Zum erneuten Versuch klicken.",
        "battray {} n'a pas pu être installé. Cliquez pour réessayer.",
        "No se pudo instalar battray {}. Haz clic para volver a intentarlo.",
    ],
    LowBattery => ["Low battery", "Słaba bateria", "Niedriger Akkustand", "Batterie faible", "Batería baja"],
    DeviceAt => ["{} is at {}%", "{}: zostało {}%", "{} ist bei {}%", "{} est à {}%", "{} está al {}%"],
}

/// The text in the display language.
pub fn tr(text: Text) -> &'static str {
    text.strings()[lang() as usize]
}

/// The text in the display language with each `{}` replaced by the next argument.
pub fn trf(text: Text, args: &[&dyn Display]) -> String {
    fill(tr(text), args)
}

fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut args = args.iter();
    let mut parts = template.split("{}");
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    for part in parts {
        if let Some(arg) = args.next() {
            out.push_str(&arg.to_string());
        }
        out.push_str(part);
    }
    out
}

/// "Every minute", "Every 5 minutes", "Every 30 seconds".
pub fn interval(secs: u64) -> String {
    interval_in(lang(), secs)
}

fn interval_in(lang: Lang, secs: u64) -> String {
    let minutes = secs.is_multiple_of(60).then_some(secs / 60);
    match (lang, minutes) {
        (Lang::En, Some(1)) => "Every minute".to_owned(),
        (Lang::En, Some(m)) => format!("Every {m} minutes"),
        (Lang::En, None) => format!("Every {secs} seconds"),
        (Lang::Pl, Some(1)) => "Co minutę".to_owned(),
        (Lang::Pl, Some(m)) => format!("Co {m} {}", polish_plural(m, "minutę", "minuty", "minut")),
        (Lang::Pl, None) => format!(
            "Co {secs} {}",
            polish_plural(secs, "sekundę", "sekundy", "sekund")
        ),
        (Lang::De, Some(1)) => "Jede Minute".to_owned(),
        (Lang::De, Some(m)) => format!("Alle {m} Minuten"),
        (Lang::De, None) => format!("Alle {secs} Sekunden"),
        (Lang::Fr, Some(1)) => "Toutes les minutes".to_owned(),
        (Lang::Fr, Some(m)) => format!("Toutes les {m} minutes"),
        (Lang::Fr, None) => format!("Toutes les {secs} secondes"),
        (Lang::Es, Some(1)) => "Cada minuto".to_owned(),
        (Lang::Es, Some(m)) => format!("Cada {m} minutos"),
        (Lang::Es, None) => format!("Cada {secs} segundos"),
    }
}

/// Polish nouns take one form for 1, another for numbers ending in 2–4 (except
/// 12–14), and a third for the rest.
fn polish_plural(n: u64, one: &'static str, few: &'static str, many: &'static str) -> &'static str {
    match (n, n % 10, n % 100) {
        (1, _, _) => one,
        (_, 2..=4, r) if !(12..=14).contains(&r) => few,
        _ => many,
    }
}

/// The time left on a charge, starting lowercase: "about 3 days left".
pub fn time_left(left: Duration) -> String {
    time_left_in(lang(), left)
}

fn time_left_in(lang: Lang, left: Duration) -> String {
    let hours = left.as_secs() / 3600;
    let days = (hours + 12) / 24;
    match (lang, hours) {
        (Lang::En, 0) => "under an hour left".to_owned(),
        (Lang::En, 1) => "about an hour left".to_owned(),
        (Lang::En, h @ ..48) => format!("about {h} hours left"),
        (Lang::En, ..1440) => format!("about {days} days left"),
        (Lang::En, _) => "over 2 months left".to_owned(),
        (Lang::Pl, 0) => "zostało mniej niż godzinę".to_owned(),
        (Lang::Pl, 1) => "zostało około godziny".to_owned(),
        (Lang::Pl, h @ ..48) => format!("zostało około {h} godzin"),
        (Lang::Pl, ..1440) => format!("zostało około {days} dni"),
        (Lang::Pl, _) => "zostało ponad 2 miesiące".to_owned(),
        (Lang::De, 0) => "noch unter einer Stunde".to_owned(),
        (Lang::De, 1) => "noch etwa eine Stunde".to_owned(),
        (Lang::De, h @ ..48) => format!("noch etwa {h} Stunden"),
        (Lang::De, ..1440) => format!("noch etwa {days} Tage"),
        (Lang::De, _) => "noch über 2 Monate".to_owned(),
        (Lang::Fr, 0) => "moins d'une heure restante".to_owned(),
        (Lang::Fr, 1) => "environ une heure restante".to_owned(),
        (Lang::Fr, h @ ..48) => format!("environ {h} heures restantes"),
        (Lang::Fr, ..1440) => format!("environ {days} jours restants"),
        (Lang::Fr, _) => "plus de 2 mois restants".to_owned(),
        (Lang::Es, 0) => "queda menos de una hora".to_owned(),
        (Lang::Es, 1) => "queda alrededor de una hora".to_owned(),
        (Lang::Es, h @ ..48) => format!("quedan unas {h} horas"),
        (Lang::Es, ..1440) => format!("quedan unos {days} días"),
        (Lang::Es, _) => "quedan más de 2 meses".to_owned(),
    }
}

/// The text with its first letter in upper case.
pub fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANGS: [Lang; 5] = [Lang::En, Lang::Pl, Lang::De, Lang::Fr, Lang::Es];

    #[test]
    fn every_translation_has_the_same_placeholders() {
        for text in Text::ALL {
            let strings = text.strings();
            let expected = strings[0].matches("{}").count();
            for s in strings {
                assert!(!s.is_empty(), "{text:?}");
                assert_eq!(s.matches("{}").count(), expected, "{text:?}: {s}");
            }
        }
    }

    #[test]
    fn fills_placeholders_in_order() {
        assert_eq!(fill("{}: {}%", &[&"Mouse", &54]), "Mouse: 54%");
        assert_eq!(fill("no args", &[]), "no args");
        assert_eq!(fill("{} left", &[]), " left");
    }

    #[test]
    fn intervals() {
        assert_eq!(interval_in(Lang::En, 30), "Every 30 seconds");
        assert_eq!(interval_in(Lang::En, 60), "Every minute");
        assert_eq!(interval_in(Lang::En, 900), "Every 15 minutes");
        assert_eq!(interval_in(Lang::Pl, 30), "Co 30 sekund");
        assert_eq!(interval_in(Lang::Pl, 60), "Co minutę");
        assert_eq!(interval_in(Lang::Pl, 120), "Co 2 minuty");
        assert_eq!(interval_in(Lang::Pl, 300), "Co 5 minut");
        assert_eq!(interval_in(Lang::Pl, 22 * 60), "Co 22 minuty");
        assert_eq!(interval_in(Lang::Pl, 12 * 60), "Co 12 minut");
        assert_eq!(interval_in(Lang::De, 300), "Alle 5 Minuten");
    }

    #[test]
    fn time_left_phrases() {
        let h = |n: u64| Duration::from_secs(n * 3600);
        assert_eq!(
            time_left_in(Lang::En, Duration::from_secs(1800)),
            "under an hour left"
        );
        assert_eq!(time_left_in(Lang::En, h(1)), "about an hour left");
        assert_eq!(time_left_in(Lang::En, h(30)), "about 30 hours left");
        assert_eq!(time_left_in(Lang::En, h(60)), "about 3 days left");
        assert_eq!(time_left_in(Lang::En, h(24 * 61)), "over 2 months left");
        assert_eq!(time_left_in(Lang::Pl, h(60)), "zostało około 3 dni");
        for lang in LANGS {
            for hours in [0, 1, 2, 47, 48, 1439, 1440] {
                assert!(!time_left_in(lang, h(hours)).is_empty());
            }
        }
    }

    #[test]
    fn capitalizes_the_first_letter() {
        assert_eq!(capitalize("about 3 days left"), "About 3 days left");
        assert_eq!(capitalize("échec"), "Échec");
        assert_eq!(capitalize(""), "");
    }
}
