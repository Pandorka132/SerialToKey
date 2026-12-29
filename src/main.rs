#![cfg_attr(all(target_os = "windows", not(test)), windows_subsystem = "windows")]

mod platform;

use enigo::{Enigo, Keyboard, Settings};
use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ComboBoxText, Label,
    Orientation, ScrolledWindow, TextView,
};
use serde::{Deserialize, Serialize};
use serialport::{DataBits, FlowControl, Parity, SerialPort, StopBits};
use std::cell::RefCell;
use std::io::ErrorKind;
use std::panic::{AssertUnwindSafe, catch_unwind};
#[cfg(windows)]
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

const APP_ID: &str = "hu.nandi.SerialToKey";
const READ_TIMEOUT: Duration = Duration::from_millis(40);
const MAX_SCAN_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
struct AppConfig {
    selected_port: String,
    baud_rate: u32,
    framing: String,
    append_enter: bool,
    start_with_windows: bool,
    auto_connect: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            selected_port: String::new(),
            baud_rate: 9600,
            framing: "CRLF (\\r\\n)".into(),
            append_enter: false,
            start_with_windows: false,
            auto_connect: false,
        }
    }
}

fn load_config() -> AppConfig {
    match confy::load(APP_ID, None) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("Nem sikerült betölteni a beállításokat: {error}");
            AppConfig::default()
        }
    }
}

fn save_config(config: &AppConfig) {
    if let Err(error) = confy::store(APP_ID, None, config) {
        eprintln!("Nem sikerült menteni a beállításokat: {error}");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Terminator {
    Cr,
    Lf,
    CrLf,
    Idle,
}

impl Terminator {
    fn from_label(label: &str) -> Self {
        match label {
            "LF (\\n)" => Self::Lf,
            "CRLF (\\r\\n)" => Self::CrLf,
            "Idle timeout" => Self::Idle,
            _ => Self::Cr,
        }
    }
}

enum WorkerCommand {
    Connect {
        port_name: String,
        baud_rate: u32,
        terminator: Terminator,
        idle_ms: u64,
        append_enter: bool,
    },
    Disconnect,
    Shutdown,
}

enum WorkerEvent {
    Status(String),
    Scan(String),
    #[cfg(windows)]
    UpdateCheck(Result<Option<platform::windows::UpdateInfo>, String>),
    #[cfg(windows)]
    UpdateDownloaded(Result<PathBuf, String>),
}

fn main() {
    let start_minimized = std::env::args().any(|arg| arg == "--minimized");
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| build_ui(app, start_minimized));
    let args: Vec<String> = std::env::args()
        .filter(|arg| arg != "--minimized")
        .collect();
    app.run_with_args(&args);
}

fn build_ui(app: &Application, start_minimized: bool) {
    let config = Rc::new(RefCell::new(load_config()));
    let (command_tx, command_rx) = mpsc::channel::<WorkerCommand>();
    let (event_tx, event_rx) = mpsc::channel::<WorkerEvent>();
    let worker_event_tx = event_tx.clone();

    thread::Builder::new()
        .name("serialtokey-worker".into())
        .spawn(move || worker_loop(command_rx, worker_event_tx))
        .expect("failed to start serial worker");

    let window = ApplicationWindow::builder()
        .application(app)
        .title("SerialToKey")
        .default_width(590)
        .default_height(590)
        .build();

    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(18);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    let heading = Label::new(Some("SerialToKey"));
    heading.add_css_class("title-1");
    heading.set_xalign(0.0);
    root.append(&heading);

    let subtitle = Label::new(Some(
        "Sorosos vonalkódolvasó → aktív alkalmazás · gyors, kiosztásfüggetlen bevitel",
    ));
    subtitle.set_xalign(0.0);
    subtitle.add_css_class("dim-label");
    root.append(&subtitle);

    let port_row = GtkBox::new(Orientation::Horizontal, 8);
    let port_label = Label::new(Some("Port"));
    port_label.set_width_chars(8);
    port_label.set_xalign(0.0);
    let port_combo = ComboBoxText::new();
    port_combo.set_hexpand(true);
    let refresh_button = Button::with_label("Frissítés");
    port_row.append(&port_label);
    port_row.append(&port_combo);
    port_row.append(&refresh_button);
    root.append(&port_row);

    let baud_row = GtkBox::new(Orientation::Horizontal, 8);
    let baud_label = Label::new(Some("Baud rate"));
    baud_label.set_width_chars(8);
    baud_label.set_xalign(0.0);
    let baud_combo = ComboBoxText::new();
    let baud_rates = ["9600", "19200", "38400", "57600", "115200"];
    for rate in baud_rates {
        baud_combo.append_text(rate);
    }
    let saved_baud = config.borrow().baud_rate.to_string();
    baud_combo.set_active(Some(
        baud_rates
            .iter()
            .position(|rate| *rate == saved_baud)
            .unwrap_or(0) as u32,
    ));
    baud_combo.set_hexpand(true);
    baud_row.append(&baud_label);
    baud_row.append(&baud_combo);
    root.append(&baud_row);

    let framing_row = GtkBox::new(Orientation::Horizontal, 8);
    let framing_label = Label::new(Some("Lezárás"));
    framing_label.set_width_chars(8);
    framing_label.set_xalign(0.0);
    let framing_combo = ComboBoxText::new();
    let framing_modes = ["CR (\\r)", "LF (\\n)", "CRLF (\\r\\n)", "Idle timeout"];
    for mode in framing_modes {
        framing_combo.append_text(mode);
    }
    let saved_framing = config.borrow().framing.clone();
    framing_combo.set_active(Some(
        framing_modes
            .iter()
            .position(|mode| *mode == saved_framing)
            .unwrap_or(2) as u32,
    ));
    framing_combo.set_hexpand(true);
    framing_row.append(&framing_label);
    framing_row.append(&framing_combo);
    root.append(&framing_row);

    let append_enter = CheckButton::with_label("Enter küldése minden leolvasás után");
    append_enter.set_active(config.borrow().append_enter);
    root.append(&append_enter);

    let auto_connect = CheckButton::with_label("Automatikus csatlakozás induláskor");
    auto_connect.set_active(config.borrow().auto_connect);
    root.append(&auto_connect);

    #[cfg(windows)]
    {
        let start_with_windows =
            CheckButton::with_label("Indítás a Windowszal (a tálcára minimalizálva)");
        start_with_windows.set_active(config.borrow().start_with_windows);
        root.append(&start_with_windows);

        let status_for_autostart = Label::new(None);
        status_for_autostart.set_xalign(0.0);
        status_for_autostart.add_css_class("dim-label");
        root.append(&status_for_autostart);

        let config_for_autostart = config.clone();
        let status_for_toggle = status_for_autostart.clone();
        start_with_windows.connect_toggled(move |check| {
            let enabled = check.is_active();
            match platform::windows::set_autostart(enabled) {
                Ok(()) => {
                    config_for_autostart.borrow_mut().start_with_windows = enabled;
                    save_config(&config_for_autostart.borrow());
                    status_for_toggle.set_text(if enabled {
                        "Automatikus indítás bekapcsolva."
                    } else {
                        "Automatikus indítás kikapcsolva."
                    });
                }
                Err(error) => {
                    status_for_toggle.set_text(&error);
                    check.set_active(!enabled);
                }
            }
        });

        if config.borrow().start_with_windows
            && let Err(error) = platform::windows::set_autostart(true)
        {
            status_for_autostart.set_text(&error);
        }
    }

    let button_row = GtkBox::new(Orientation::Horizontal, 8);
    let connect_button = Button::with_label("Csatlakozás");
    connect_button.add_css_class("suggested-action");
    let disconnect_button = Button::with_label("Leválasztás");
    disconnect_button.set_sensitive(false);
    button_row.append(&connect_button);
    button_row.append(&disconnect_button);
    root.append(&button_row);

    let status = Label::new(Some("Nincs csatlakoztatva"));
    status.set_xalign(0.0);
    status.add_css_class("dim-label");
    root.append(&status);

    let last_scan_title = Label::new(Some("Utolsó beolvasás"));
    last_scan_title.set_xalign(0.0);
    last_scan_title.add_css_class("heading");
    root.append(&last_scan_title);

    let last_scan = Label::new(Some("—"));
    last_scan.set_xalign(0.0);
    last_scan.set_selectable(true);
    last_scan.set_wrap(true);
    last_scan.add_css_class("monospace");
    root.append(&last_scan);

    let history_title = Label::new(Some("Előzmények"));
    history_title.set_xalign(0.0);
    history_title.add_css_class("heading");
    root.append(&history_title);

    let history = TextView::new();
    history.set_editable(false);
    history.set_cursor_visible(false);
    history.set_monospace(true);
    history.set_wrap_mode(gtk::WrapMode::Char);
    let history_scroll = ScrolledWindow::builder()
        .vexpand(true)
        .child(&history)
        .build();
    root.append(&history_scroll);

    let footer = Label::new(Some(
        "Linux Wayland: a billentyűzetvezérléshez a rendszer engedélykérése szükséges lehet.",
    ));
    footer.set_xalign(0.0);
    footer.set_wrap(true);
    footer.add_css_class("dim-label");
    root.append(&footer);

    window.set_child(Some(&root));

    refresh_ports(&port_combo);
    if !config.borrow().selected_port.is_empty() {
        port_combo.set_active_id(Some(&config.borrow().selected_port));
    }

    {
        let port_combo = port_combo.clone();
        refresh_button.connect_clicked(move |_| refresh_ports(&port_combo));
    }

    {
        let config = config.clone();
        let port_combo = port_combo.clone();
        port_combo.connect_changed(move |combo| {
            config.borrow_mut().selected_port = combo
                .active_text()
                .map(|value| value.to_string())
                .unwrap_or_default();
            save_config(&config.borrow());
        });
    }

    {
        let config = config.clone();
        baud_combo.connect_changed(move |combo| {
            if let Some(value) = combo.active_text()
                && let Ok(rate) = value.parse::<u32>()
            {
                config.borrow_mut().baud_rate = rate;
                save_config(&config.borrow());
            }
        });
    }

    {
        let config = config.clone();
        framing_combo.connect_changed(move |combo| {
            if let Some(value) = combo.active_text() {
                config.borrow_mut().framing = value.to_string();
                save_config(&config.borrow());
            }
        });
    }

    {
        let config = config.clone();
        append_enter.connect_toggled(move |check| {
            config.borrow_mut().append_enter = check.is_active();
            save_config(&config.borrow());
        });
    }

    {
        let config = config.clone();
        auto_connect.connect_toggled(move |check| {
            config.borrow_mut().auto_connect = check.is_active();
            save_config(&config.borrow());
        });
    }

    {
        let tx = command_tx.clone();
        let config = config.clone();
        let port_combo = port_combo.clone();
        let baud_combo = baud_combo.clone();
        let framing_combo = framing_combo.clone();
        let append_enter = append_enter.clone();
        let status = status.clone();
        let connect_button_signal = connect_button.clone();
        let connect_button_in = connect_button.clone();
        let disconnect_button = disconnect_button.clone();

        connect_button_signal.connect_clicked(move |_| {
            let Some(port_name) = port_combo.active_text() else {
                status.set_text("Válassz ki egy soros portot.");
                return;
            };
            let baud_rate = baud_combo
                .active_text()
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(9600);
            let framing = framing_combo
                .active_text()
                .map(|value| Terminator::from_label(value.as_str()))
                .unwrap_or(Terminator::CrLf);
            let append = append_enter.is_active();

            {
                let mut saved = config.borrow_mut();
                saved.selected_port = port_name.to_string();
                saved.baud_rate = baud_rate;
                saved.framing = framing_combo
                    .active_text()
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                saved.append_enter = append;
                save_config(&saved);
            }

            connect_button_in.set_sensitive(false);
            status.set_text("Csatlakozás…");
            let _ = tx.send(WorkerCommand::Connect {
                port_name: port_name.to_string(),
                baud_rate,
                terminator: framing,
                idle_ms: 150,
                append_enter: append,
            });
            disconnect_button.set_sensitive(true);
        });
    }

    {
        let tx = command_tx.clone();
        let status = status.clone();
        let connect_button = connect_button.clone();
        let disconnect_button_signal = disconnect_button.clone();
        let disconnect_button_in = disconnect_button.clone();
        disconnect_button_signal.connect_clicked(move |_| {
            let _ = tx.send(WorkerCommand::Disconnect);
            status.set_text("Leválasztás…");
            disconnect_button_in.set_sensitive(false);
            connect_button.set_sensitive(true);
        });
    }

    {
        let status = status.clone();
        let last_scan = last_scan.clone();
        let history = history.clone();
        let connect_button = connect_button.clone();
        let disconnect_button = disconnect_button.clone();
        #[cfg(windows)]
        let window_for_updates = window.clone();
        #[cfg(windows)]
        let app_for_updates = app.clone();
        #[cfg(windows)]
        let command_tx_for_updates = command_tx.clone();
        #[cfg(windows)]
        let update_result_tx = event_tx.clone();
        glib::timeout_add_local(Duration::from_millis(80), move || {
            loop {
                match event_rx.try_recv() {
                    Ok(WorkerEvent::Status(message)) => {
                        status.set_text(&message);
                        if message.starts_with("Csatlakozva:") {
                            connect_button.set_sensitive(false);
                            disconnect_button.set_sensitive(true);
                        } else if message == "Leválasztva"
                            || message.starts_with("Hiba: nem sikerült megnyitni")
                            || message.starts_with("Hiba: billentyűzet-inicializálás")
                            || message.starts_with("Hiba: soros olvasási hiba")
                        {
                            connect_button.set_sensitive(true);
                            disconnect_button.set_sensitive(false);
                        }
                    }
                    Ok(WorkerEvent::Scan(value)) => {
                        last_scan.set_text(&value);
                        let buffer = history.buffer();
                        let mut end = buffer.end_iter();
                        buffer.insert(&mut end, &format!("{value}\n"));
                    }
                    #[cfg(windows)]
                    Ok(WorkerEvent::UpdateCheck(result)) => match result {
                        Ok(Some(info)) => {
                            let dialog = gtk::MessageDialog::builder()
                                .transient_for(&window_for_updates)
                                .modal(true)
                                .message_type(gtk::MessageType::Info)
                                .buttons(gtk::ButtonsType::YesNo)
                                .text(format!("Elérhető a SerialToKey {} verziója.", info.version))
                                .secondary_text("Letöltsem és telepítsem most? A program bezárul a frissítés idejére.")
                                .build();
                            let event_tx = update_result_tx.clone();
                            let status = status.clone();
                            dialog.connect_response(move |dialog, response| {
                                dialog.close();
                                if response == gtk::ResponseType::Yes {
                                    status.set_text("Frissítés letöltése és ellenőrzése…");
                                    let event_tx = event_tx.clone();
                                    let info = info.clone();
                                    thread::spawn(move || {
                                        let result = platform::windows::download_update(&info);
                                        let _ =
                                            event_tx.send(WorkerEvent::UpdateDownloaded(result));
                                    });
                                }
                            });
                            dialog.present();
                        }
                        Ok(None) => status.set_text("A SerialToKey naprakész."),
                        Err(error) => status.set_text(&format!("Frissítési hiba: {error}")),
                    },
                    #[cfg(windows)]
                    Ok(WorkerEvent::UpdateDownloaded(result)) => match result {
                        Ok(installer) => {
                            status.set_text("A frissítés telepítője elindul…");
                            match std::process::Command::new(installer)
                                .args([
                                    "/VERYSILENT",
                                    "/SUPPRESSMSGBOXES",
                                    "/NORESTART",
                                    "/CLOSEAPPLICATIONS",
                                ])
                                .spawn()
                            {
                                Ok(_) => {
                                    let _ = command_tx_for_updates.send(WorkerCommand::Shutdown);
                                    app_for_updates.quit();
                                    return glib::ControlFlow::Break;
                                }
                                Err(error) => status.set_text(&format!(
                                    "Nem sikerült elindítani a telepítőt: {error}"
                                )),
                            }
                        }
                        Err(error) => status.set_text(&format!("Frissítési hiba: {error}")),
                    },
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        status.set_text("A háttérfolyamat leállt.");
                        return glib::ControlFlow::Break;
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    }

    #[cfg(windows)]
    let tray = match platform::windows::create_tray() {
        Ok((tray, show_id, update_id, quit_id)) => Some((tray, show_id, update_id, quit_id)),
        Err(error) => {
            status.set_text(&error);
            None
        }
    };
    #[cfg(not(windows))]
    let tray: Option<()> = None;

    let tray_available = tray.is_some();
    {
        let tx = command_tx.clone();
        window.connect_close_request(move |window| {
            if tray_available {
                window.set_visible(false);
                glib::Propagation::Stop
            } else {
                let _ = tx.send(WorkerCommand::Shutdown);
                glib::Propagation::Proceed
            }
        });
    }

    #[cfg(windows)]
    if let Some((tray_icon, show_id, update_id, quit_id)) = tray {
        let window_for_tray = window.clone();
        let app_for_tray = app.clone();
        let tx_for_tray = command_tx.clone();
        let tx_for_update = event_tx.clone();
        glib::timeout_add_local(Duration::from_millis(100), move || {
            for event in tray_icon::menu::MenuEvent::receiver().try_iter() {
                if event.id == show_id {
                    window_for_tray.present();
                } else if event.id == update_id {
                    window_for_tray.present();
                    let tx = tx_for_update.clone();
                    thread::spawn(move || {
                        let result = platform::windows::check_for_update();
                        let _ = tx.send(WorkerEvent::UpdateCheck(result));
                    });
                } else if event.id == quit_id {
                    let _ = tx_for_tray.send(WorkerCommand::Shutdown);
                    app_for_tray.quit();
                    return glib::ControlFlow::Break;
                }
            }
            for event in tray_icon::TrayIconEvent::receiver().try_iter() {
                if matches!(event, tray_icon::TrayIconEvent::DoubleClick { .. }) {
                    window_for_tray.present();
                }
            }
            let _keep_tray_alive = &tray_icon;
            glib::ControlFlow::Continue
        });
    }

    if start_minimized && tray_available {
        window.set_visible(false);
    } else {
        window.present();
    }

    if config.borrow().auto_connect && !config.borrow().selected_port.is_empty() {
        let connect_button = connect_button.clone();
        glib::idle_add_local_once(move || connect_button.emit_clicked());
    }
}

fn refresh_ports(combo: &ComboBoxText) {
    combo.remove_all();
    match serialport::available_ports() {
        Ok(mut ports) => {
            ports.sort_by(|a, b| a.port_name.cmp(&b.port_name));
            for port in ports {
                combo.append(Some(&port.port_name), &port.port_name);
            }
            if combo.active().is_none() {
                combo.set_active(Some(0));
            }
        }
        Err(error) => {
            combo.append_text(&format!("Portlista hiba: {error}"));
            combo.set_active(Some(0));
        }
    }
}

fn worker_loop(command_rx: Receiver<WorkerCommand>, event_tx: Sender<WorkerEvent>) {
    let mut port: Option<Box<dyn SerialPort>> = None;
    let mut enigo: Option<Enigo> = None;
    let mut pending = Vec::<u8>::new();
    let mut terminator = Terminator::CrLf;
    let mut idle_ms = 150_u64;
    let mut append_enter = false;
    let mut last_byte_at = Instant::now();
    let mut skip_next_lf = false;
    let mut read_buffer = [0_u8; 1024];

    loop {
        match command_rx.try_recv() {
            Ok(WorkerCommand::Connect {
                port_name,
                baud_rate,
                terminator: selected_terminator,
                idle_ms: selected_idle_ms,
                append_enter: selected_append_enter,
            }) => {
                port = None;
                enigo = None;
                pending.clear();
                skip_next_lf = false;

                let settings = Settings {
                    linux_delay: 0,
                    #[cfg(target_os = "linux")]
                    x11_display: if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                        Some("__serialtokey_wayland_only__".to_string())
                    } else {
                        None
                    },
                    ..Settings::default()
                };

                match serialport::new(&port_name, baud_rate)
                    .data_bits(DataBits::Eight)
                    .parity(Parity::None)
                    .stop_bits(StopBits::One)
                    .flow_control(FlowControl::None)
                    .timeout(READ_TIMEOUT)
                    .open()
                {
                    Ok(opened_port) => {
                        let _ = event_tx.send(WorkerEvent::Status(
                            "Soros port megnyitva; billentyűzetkapcsolat inicializálása…".into(),
                        ));
                        match catch_unwind(AssertUnwindSafe(|| Enigo::new(&settings))) {
                            Ok(Ok(keyboard)) => {
                                port = Some(opened_port);
                                enigo = Some(keyboard);
                                terminator = selected_terminator;
                                idle_ms = selected_idle_ms;
                                append_enter = selected_append_enter;
                                last_byte_at = Instant::now();
                                let _ = event_tx.send(WorkerEvent::Status(format!(
                                    "Csatlakozva: {port_name} · {baud_rate} baud · 8N1"
                                )));
                            }
                            Ok(Err(error)) => {
                                let _ = event_tx.send(WorkerEvent::Status(format!(
                                    "Hiba: billentyűzet-inicializálás sikertelen: {error}"
                                )));
                            }
                            Err(_) => {
                                let _ = event_tx.send(WorkerEvent::Status(
                                    "Hiba: a Wayland beviteli engedélykérése sikertelen vagy elutasított.".into(),
                                ));
                            }
                        }
                    }
                    Err(error) => {
                        let _ = event_tx.send(WorkerEvent::Status(format!(
                            "Hiba: nem sikerült megnyitni {port_name}: {error}"
                        )));
                    }
                }
            }
            Ok(WorkerCommand::Disconnect) => {
                port = None;
                enigo = None;
                pending.clear();
                skip_next_lf = false;
                let _ = event_tx.send(WorkerEvent::Status("Leválasztva".into()));
            }
            Ok(WorkerCommand::Shutdown) => break,
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => break,
        }

        if let Some(active_port) = port.as_mut() {
            match active_port.read(&mut read_buffer) {
                Ok(0) => {}
                Ok(count) => {
                    last_byte_at = Instant::now();
                    let scans = extract_scans(
                        &mut pending,
                        &read_buffer[..count],
                        terminator,
                        &mut skip_next_lf,
                    );
                    for scan in scans {
                        deliver_scan(&scan, enigo.as_mut(), append_enter, &event_tx);
                    }
                    if pending.len() > MAX_SCAN_BYTES {
                        pending.clear();
                        let _ = event_tx.send(WorkerEvent::Status(
                            "Hiba: a beolvasás túl hosszú, eldobtam (64 KiB felett).".into(),
                        ));
                    }
                }
                Err(error)
                    if error.kind() == ErrorKind::TimedOut
                        || error.kind() == ErrorKind::WouldBlock
                        || error.kind() == ErrorKind::Interrupted => {}
                Err(error) => {
                    port = None;
                    enigo = None;
                    pending.clear();
                    let _ = event_tx.send(WorkerEvent::Status(format!(
                        "Hiba: soros olvasási hiba: {error}"
                    )));
                }
            }

            if terminator == Terminator::Idle
                && !pending.is_empty()
                && last_byte_at.elapsed() >= Duration::from_millis(idle_ms)
            {
                let scan = decode_scan(&pending);
                pending.clear();
                deliver_scan(&scan, enigo.as_mut(), append_enter, &event_tx);
            }
        } else {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn extract_scans(
    pending: &mut Vec<u8>,
    bytes: &[u8],
    terminator: Terminator,
    skip_next_lf: &mut bool,
) -> Vec<String> {
    let mut scans = Vec::new();

    for &byte in bytes {
        if *skip_next_lf {
            *skip_next_lf = false;
            if byte == b'\n' {
                continue;
            }
        }

        let is_end = match terminator {
            Terminator::Cr | Terminator::CrLf => byte == b'\r',
            Terminator::Lf => byte == b'\n',
            Terminator::Idle => false,
        };

        if is_end {
            if !pending.is_empty() {
                scans.push(decode_scan(pending));
                pending.clear();
            }
            if terminator == Terminator::CrLf {
                *skip_next_lf = true;
            }
        } else {
            pending.push(byte);
        }
    }

    scans
}

fn decode_scan(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn deliver_scan(
    scan: &str,
    enigo: Option<&mut Enigo>,
    append_enter: bool,
    event_tx: &Sender<WorkerEvent>,
) {
    if scan.is_empty() {
        return;
    }

    let Some(keyboard) = enigo else {
        let _ = event_tx.send(WorkerEvent::Status(
            "Hiba: nincs aktív billentyűzetkapcsolat.".into(),
        ));
        return;
    };

    match keyboard.text(scan) {
        Ok(()) => {
            if append_enter
                && let Err(error) = keyboard.key(enigo::Key::Return, enigo::Direction::Click)
            {
                let _ = event_tx.send(WorkerEvent::Status(format!(
                    "Hiba: az Enter elküldése nem sikerült: {error}"
                )));
                return;
            }
            let _ = event_tx.send(WorkerEvent::Scan(scan.to_string()));
        }
        Err(error) => {
            let _ = event_tx.send(WorkerEvent::Status(format!(
                "Hiba: a billentyűzetbevitel nem sikerült: {error}"
            )));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Terminator, extract_scans};

    #[test]
    fn keeps_global_prefix_in_scan() {
        let mut pending = Vec::new();
        let mut skip_next_lf = false;
        let scans = extract_scans(
            &mut pending,
            b"@123456\r",
            Terminator::Cr,
            &mut skip_next_lf,
        );
        assert_eq!(scans, ["@123456"]);
        assert!(pending.is_empty());
    }

    #[test]
    fn handles_crlf_split_across_reads() {
        let mut pending = Vec::new();
        let mut skip_next_lf = false;
        let first = extract_scans(
            &mut pending,
            b"first\r",
            Terminator::CrLf,
            &mut skip_next_lf,
        );
        let second = extract_scans(
            &mut pending,
            b"\nsecond\r\n",
            Terminator::CrLf,
            &mut skip_next_lf,
        );
        assert_eq!(first, ["first"]);
        assert_eq!(second, ["second"]);
        assert!(pending.is_empty());
    }

    #[test]
    fn handles_multiple_scans_in_one_read() {
        let mut pending = Vec::new();
        let mut skip_next_lf = false;
        let scans = extract_scans(
            &mut pending,
            b"@one\r@two\r",
            Terminator::Cr,
            &mut skip_next_lf,
        );
        assert_eq!(scans, ["@one", "@two"]);
        assert!(pending.is_empty());
    }
}
