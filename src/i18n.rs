#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Hungarian,
    English,
}

impl Language {
    pub fn from_code(code: &str) -> Self {
        if code.eq_ignore_ascii_case("en") {
            Self::English
        } else {
            Self::Hungarian
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Hungarian => "hu",
            Self::English => "en",
        }
    }
}

pub fn text(language: Language, key: &str) -> &'static str {
    let english = language == Language::English;
    match key {
        "language" => {
            if english {
                "Language"
            } else {
                "Nyelv"
            }
        }
        "subtitle" => {
            if english {
                "Serial barcode scanner → focused app · fast, keyboard-layout-independent input"
            } else {
                "Soros vonalkódolvasó → aktív alkalmazás · gyors, kiosztásfüggetlen bevitel"
            }
        }
        "port" => "Port",
        "refresh" => {
            if english {
                "Refresh"
            } else {
                "Frissítés"
            }
        }
        "terminator" => {
            if english {
                "Terminator"
            } else {
                "Lezárás"
            }
        }
        "append_enter" => {
            if english {
                "Send Enter after every scan"
            } else {
                "Enter küldése minden leolvasás után"
            }
        }
        "auto_connect" => {
            if english {
                "Connect automatically on startup"
            } else {
                "Automatikus csatlakozás induláskor"
            }
        }
        "autostart" => {
            if english {
                "Start with Windows (minimized to tray)"
            } else {
                "Indítás a Windowszal (a tálcára minimalizálva)"
            }
        }
        "connect" => {
            if english {
                "Connect"
            } else {
                "Csatlakozás"
            }
        }
        "disconnect" => {
            if english {
                "Disconnect"
            } else {
                "Leválasztás"
            }
        }
        "disconnected" => {
            if english {
                "Not connected"
            } else {
                "Nincs csatlakoztatva"
            }
        }
        "last_scan" => {
            if english {
                "Last scan"
            } else {
                "Utolsó beolvasás"
            }
        }
        "history" => {
            if english {
                "History"
            } else {
                "Előzmények"
            }
        }
        "wayland_note" => {
            if english {
                "Linux Wayland: the system may ask you to grant keyboard control."
            } else {
                "Linux Wayland: a billentyűzetvezérléshez a rendszer engedélykérése szükséges lehet."
            }
        }
        "update_title" => {
            if english {
                "Update with Chocolatey?"
            } else {
                "Frissítés Chocolatey-val?"
            }
        }
        "update_body" => {
            if english {
                "Chocolatey will check for and install the latest version. Administrator approval is required."
            } else {
                "A Chocolatey ellenőrzi és telepíti a legújabb verziót. A folyamathoz rendszergazdai jóváhagyás szükséges."
            }
        }
        "update_starting" => {
            if english {
                "Starting Chocolatey update…"
            } else {
                "Chocolatey frissítés indítása…"
            }
        }
        "update_finished" => {
            if english {
                "Chocolatey update operation finished."
            } else {
                "A Chocolatey frissítési művelet befejeződött."
            }
        }
        "select_port" => {
            if english {
                "Select a serial port."
            } else {
                "Válassz ki egy soros portot."
            }
        }
        "connecting" => {
            if english {
                "Connecting…"
            } else {
                "Csatlakozás…"
            }
        }
        "disconnecting" => {
            if english {
                "Disconnecting…"
            } else {
                "Leválasztás…"
            }
        }
        "worker_stopped" => {
            if english {
                "Background worker stopped."
            } else {
                "A háttérfolyamat leállt."
            }
        }
        "autostart_on" => {
            if english {
                "Startup enabled."
            } else {
                "Automatikus indítás bekapcsolva."
            }
        }
        "autostart_off" => {
            if english {
                "Startup disabled."
            } else {
                "Automatikus indítás kikapcsolva."
            }
        }
        _ => "",
    }
}

pub fn status(language: Language, message: &str) -> String {
    if language == Language::Hungarian {
        return message.to_owned();
    }
    let exact = match message {
        "Leválasztva" => "Disconnected".to_owned(),
        "Soros port megnyitva; billentyűzetkapcsolat inicializálása…" => {
            "Serial port opened; initializing keyboard input…".to_owned()
        }
        "Hiba: a Wayland beviteli engedélykérése sikertelen vagy elutasított." => {
            "Error: the Wayland input permission request failed or was denied.".to_owned()
        }
        "Hiba: a beolvasás túl hosszú, eldobtam (64 KiB felett)." => {
            "Error: scan was too long and was discarded (over 64 KiB).".to_owned()
        }
        "Hiba: nincs aktív billentyűzetkapcsolat." => {
            "Error: no active keyboard connection.".to_owned()
        }
        "A háttérfolyamat leállt." => "Background worker stopped.".to_owned(),
        _ => String::new(),
    };
    if !exact.is_empty() {
        return exact;
    }
    if let Some(rest) = message.strip_prefix("Csatlakozva: ") {
        return format!("Connected: {rest}");
    }
    if let Some(rest) = message.strip_prefix("Hiba: nem sikerült megnyitni ") {
        return format!("Error: could not open {rest}");
    }
    if let Some(rest) = message.strip_prefix("Hiba: billentyűzet-inicializálás sikertelen: ") {
        return format!("Error: keyboard initialization failed: {rest}");
    }
    if let Some(rest) = message.strip_prefix("Hiba: soros olvasási hiba: ") {
        return format!("Error: serial read failed: {rest}");
    }
    if let Some(rest) = message.strip_prefix("Hiba: az Enter elküldése nem sikerült: ") {
        return format!("Error: failed to send Enter: {rest}");
    }
    if let Some(rest) = message.strip_prefix("Hiba: a billentyűzetbevitel nem sikerült: ") {
        return format!("Error: keyboard input failed: {rest}");
    }
    if let Some(rest) = message.strip_prefix("Frissítési hiba: ") {
        return format!("Update error: {}", translate_platform_error(rest));
    }
    if let Some(rest) = message.strip_prefix("Portlista hiba: ") {
        return format!("Port list error: {rest}");
    }
    for (hu, en) in [
        (
            "Nem sikerült megnyitni az automatikus indítás registry-kulcsát:",
            "Could not open the startup registry key:",
        ),
        (
            "Nem sikerült lekérni az alkalmazás útvonalát:",
            "Could not determine the application path:",
        ),
        (
            "Nem sikerült beállítani az automatikus indítást:",
            "Could not enable startup:",
        ),
        (
            "Nem sikerült kikapcsolni az automatikus indítást:",
            "Could not disable startup:",
        ),
        (
            "Nem sikerült létrehozni a tálcamenüt:",
            "Could not create the tray menu:",
        ),
        (
            "Nem sikerült létrehozni a tálcaikont:",
            "Could not create the tray icon:",
        ),
        (
            "Nem sikerült elindítani a Chocolatey frissítést:",
            "Could not start the Chocolatey update:",
        ),
    ] {
        if let Some(rest) = message.strip_prefix(hu) {
            return format!("{en}{rest}");
        }
    }
    message.to_owned()
}

fn translate_platform_error(message: &str) -> String {
    match message {
        "A Chocolatey nincs telepítve. Telepítsd a Chocolatey CLI-t, majd próbáld újra." => {
            "Chocolatey is not installed. Install the Chocolatey CLI and try again.".into()
        }
        "A rendszergazdai jóváhagyást elutasítottad." => {
            "Administrator approval was declined.".into()
        }
        other if other.starts_with("A Chocolatey frissítés sikertelen:") => other.replacen(
            "A Chocolatey frissítés sikertelen:",
            "Chocolatey update failed:",
            1,
        ),
        other if other.starts_with("A Chocolatey frissítés sikertelen (kilépési kód:") => {
            other.replacen(
                "A Chocolatey frissítés sikertelen (kilépési kód:",
                "Chocolatey update failed (exit code:",
                1,
            )
        }
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Language, status, text};

    #[test]
    fn language_code_defaults_to_hungarian_and_accepts_english() {
        assert_eq!(Language::from_code("en"), Language::English);
        assert_eq!(Language::from_code("HU"), Language::Hungarian);
        assert_eq!(Language::from_code("unknown"), Language::Hungarian);
    }

    #[test]
    fn ui_strings_are_available_in_both_languages() {
        assert_eq!(text(Language::English, "connect"), "Connect");
        assert_eq!(text(Language::Hungarian, "connect"), "Csatlakozás");
    }

    #[test]
    fn worker_status_is_translated() {
        assert_eq!(status(Language::English, "Leválasztva"), "Disconnected");
        assert_eq!(status(Language::Hungarian, "Leválasztva"), "Leválasztva");
        assert!(
            status(Language::English, "Csatlakozva: COM3 · 9600 baud · 8N1")
                .starts_with("Connected:")
        );
    }
}
