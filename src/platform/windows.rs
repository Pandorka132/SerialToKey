use std::rc::Rc;
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuItem},
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "SerialToKey";

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(RUN_KEY).map_err(|error| {
        format!("Nem sikerült megnyitni az automatikus indítás registry-kulcsát: {error}")
    })?;

    if enabled {
        let executable = std::env::current_exe()
            .map_err(|error| format!("Nem sikerült lekérni az alkalmazás útvonalát: {error}"))?;
        let command = format!("\"{}\" --minimized", executable.display());
        key.set_value(RUN_VALUE, &command)
            .map_err(|error| format!("Nem sikerült beállítani az automatikus indítást: {error}"))?;
    } else if key.get_value::<String, _>(RUN_VALUE).is_ok() {
        key.delete_value(RUN_VALUE).map_err(|error| {
            format!("Nem sikerült kikapcsolni az automatikus indítást: {error}")
        })?;
    }

    Ok(())
}

pub fn create_tray(
    language: crate::i18n::Language,
) -> Result<(Rc<TrayIcon>, String, String, String), String> {
    let english = language == crate::i18n::Language::English;
    let show_item = MenuItem::with_id(
        "show",
        if english {
            "Open SerialToKey"
        } else {
            "SerialToKey megnyitása"
        },
        true,
        None,
    );
    let update_item = MenuItem::with_id(
        "update",
        if english {
            "Check for updates"
        } else {
            "Frissítések keresése"
        },
        true,
        None,
    );
    let quit_item = MenuItem::with_id("quit", if english { "Exit" } else { "Kilépés" }, true, None);
    let menu = Menu::with_items(&[&show_item, &update_item, &quit_item])
        .map_err(|error| format!("Nem sikerült létrehozni a tálcamenüt: {error}"))?;

    let icon = Icon::from_rgba(make_icon_pixels(), 16, 16)
        .map_err(|error| format!("Nem sikerült létrehozni a tálcaikont: {error}"))?;

    let tray = TrayIconBuilder::new()
        .with_tooltip(if english {
            "SerialToKey – barcode scanner"
        } else {
            "SerialToKey – vonalkódolvasó"
        })
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .map_err(|error| format!("Nem sikerült létrehozni a tálcaikont: {error}"))?;

    Ok((
        Rc::new(tray),
        "show".to_string(),
        "update".to_string(),
        "quit".to_string(),
    ))
}

pub fn set_tray_language(tray: &TrayIcon, language: crate::i18n::Language) -> Result<(), String> {
    let english = language == crate::i18n::Language::English;
    let show_item = MenuItem::with_id(
        "show",
        if english {
            "Open SerialToKey"
        } else {
            "SerialToKey megnyitása"
        },
        true,
        None,
    );
    let update_item = MenuItem::with_id(
        "update",
        if english {
            "Check for updates"
        } else {
            "Frissítések keresése"
        },
        true,
        None,
    );
    let quit_item = MenuItem::with_id("quit", if english { "Exit" } else { "Kilépés" }, true, None);
    let menu = Menu::with_items(&[&show_item, &update_item, &quit_item])
        .map_err(|error| format!("Nem sikerült létrehozni a tálcamenüt: {error}"))?;
    tray.set_menu(Some(Box::new(menu)));
    tray.set_tooltip(Some(if english {
        "SerialToKey – barcode scanner"
    } else {
        "SerialToKey – vonalkódolvasó"
    }))
    .map_err(|error| format!("Nem sikerült frissíteni a tálcaikont: {error}"))?;
    Ok(())
}

fn make_icon_pixels() -> Vec<u8> {
    let mut pixels = vec![0_u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let background = [32, 99, 174, 255];
            let barcode = [255, 255, 255, 255];
            let is_bar = (2..14).contains(&y) && matches!(x, 3 | 4 | 6 | 7 | 10 | 12 | 13);
            let color = if is_bar { barcode } else { background };
            let offset = (y * 16 + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }
    pixels
}

pub fn upgrade_with_chocolatey() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const POWERSHELL: &str = r#"
$ErrorActionPreference = 'Stop'
if (-not (Get-Command choco.exe -ErrorAction SilentlyContinue)) {
    [Console]::Error.WriteLine('Chocolatey CLI nem található.')
    exit 9009
}
try {
    $process = Start-Process -FilePath 'choco.exe' -ArgumentList @('upgrade', 'serialtokey', '-y', '--no-progress') -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ErrorAction Stop
    exit $process.ExitCode
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    if ($_.Exception.HResult -eq -2147023673) {
        exit 1223
    }
    exit 1
}
"#;

    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            POWERSHELL,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| format!("Nem sikerült elindítani a Chocolatey frissítést: {error}"))?;

    if output.status.success() {
        return Ok(());
    }

    match output.status.code() {
        Some(9009) => Err(
            "A Chocolatey nincs telepítve. Telepítsd a Chocolatey CLI-t, majd próbáld újra."
                .to_string(),
        ),
        Some(1223) => Err("A rendszergazdai jóváhagyást elutasítottad.".to_string()),
        code => {
            let details = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if details.is_empty() {
                Err(format!(
                    "A Chocolatey frissítés sikertelen (kilépési kód: {}).",
                    code.map_or_else(|| "ismeretlen".to_string(), |value| value.to_string())
                ))
            } else {
                Err(format!("A Chocolatey frissítés sikertelen: {details}"))
            }
        }
    }
}
