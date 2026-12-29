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

pub fn create_tray() -> Result<(TrayIcon, String, String, String), String> {
    let show_item = MenuItem::with_id("show", "SerialToKey megnyitása", true, None);
    let update_item = MenuItem::with_id("update", "Frissítések keresése", true, None);
    let quit_item = MenuItem::with_id("quit", "Kilépés", true, None);
    let menu = Menu::with_items(&[&show_item, &update_item, &quit_item])
        .map_err(|error| format!("Nem sikerült létrehozni a tálcamenüt: {error}"))?;

    let icon = Icon::from_rgba(make_icon_pixels(), 16, 16)
        .map_err(|error| format!("Nem sikerült létrehozni a tálcaikont: {error}"))?;

    let tray = TrayIconBuilder::new()
        .with_tooltip("SerialToKey – vonalkódolvasó")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .map_err(|error| format!("Nem sikerült létrehozni a tálcaikont: {error}"))?;

    Ok((
        tray,
        "show".to_string(),
        "update".to_string(),
        "quit".to_string(),
    ))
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

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub installer_url: String,
    pub checksum_url: String,
}

#[derive(serde::Deserialize)]
struct GitHubRelease {
    tag_name: String,
    assets: Vec<GitHubAsset>,
}

#[derive(serde::Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

pub fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let mut response =
        ureq::get("https://api.github.com/repos/Pandorka132/SerialToKey/releases/latest")
            .header("User-Agent", "SerialToKey")
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|error| format!("GitHub frissítési ellenőrzés sikertelen: {error}"))?;
    let release: GitHubRelease = response
        .body_mut()
        .read_json()
        .map_err(|error| format!("A GitHub kiadás adatai hibásak: {error}"))?;

    let latest_text = release.tag_name.trim_start_matches('v');
    let latest = semver::Version::parse(latest_text)
        .map_err(|error| format!("A kiadás verziócímkéje érvénytelen ({latest_text}): {error}"))?;
    let current = semver::Version::parse(env!("CARGO_PKG_VERSION"))
        .map_err(|error| format!("Az alkalmazás verziója érvénytelen: {error}"))?;

    if latest <= current {
        return Ok(None);
    }

    let installer_url = release
        .assets
        .iter()
        .find(|asset| asset.name == "SerialToKey-Setup.exe")
        .map(|asset| asset.browser_download_url.clone())
        .ok_or_else(|| "A GitHub Release nem tartalmazza a Windows telepítőt.".to_string())?;
    let checksum_url = release
        .assets
        .iter()
        .find(|asset| asset.name == "SerialToKey-Setup.exe.sha256")
        .map(|asset| asset.browser_download_url.clone())
        .ok_or_else(|| {
            "A GitHub Release nem tartalmazza a telepítő SHA-256 ellenőrzőösszegét.".to_string()
        })?;

    Ok(Some(UpdateInfo {
        version: latest.to_string(),
        installer_url,
        checksum_url,
    }))
}

pub fn download_update(info: &UpdateInfo) -> Result<std::path::PathBuf, String> {
    use sha2::{Digest, Sha256};
    use std::fs;
    use std::io::Write;

    let mut checksum_response = ureq::get(&info.checksum_url)
        .header("User-Agent", "SerialToKey")
        .call()
        .map_err(|error| format!("Az ellenőrzőösszeg letöltése sikertelen: {error}"))?;
    let checksum_text = checksum_response
        .body_mut()
        .read_to_string()
        .map_err(|error| format!("Az ellenőrzőösszeg olvasása sikertelen: {error}"))?;
    let expected_hash = checksum_text
        .split_whitespace()
        .next()
        .ok_or_else(|| "A GitHub által közzétett ellenőrzőösszeg üres.".to_string())?
        .to_ascii_lowercase();

    let mut installer_response = ureq::get(&info.installer_url)
        .header("User-Agent", "SerialToKey")
        .call()
        .map_err(|error| format!("A frissítő letöltése sikertelen: {error}"))?;
    let installer_bytes = installer_response
        .body_mut()
        .with_config()
        .limit(150 * 1024 * 1024)
        .read_to_vec()
        .map_err(|error| format!("A frissítő letöltése sikertelen: {error}"))?;

    let actual_hash = format!("{:x}", Sha256::digest(&installer_bytes));
    if actual_hash != expected_hash {
        return Err(
            "A letöltött telepítő SHA-256 ellenőrzése nem sikerült; a fájl nem indul el.".into(),
        );
    }
    if installer_bytes.len() < 2 || &installer_bytes[..2] != b"MZ" {
        return Err("A letöltött fájl nem érvényes Windows telepítő.".into());
    }

    let installer_path = std::env::temp_dir().join("SerialToKey-Setup-update.exe");
    let mut file = fs::File::create(&installer_path)
        .map_err(|error| format!("Nem sikerült elmenteni a frissítőt: {error}"))?;
    file.write_all(&installer_bytes)
        .map_err(|error| format!("Nem sikerült elmenteni a frissítőt: {error}"))?;
    file.sync_all()
        .map_err(|error| format!("Nem sikerült véglegesíteni a frissítőt: {error}"))?;

    Ok(installer_path)
}
