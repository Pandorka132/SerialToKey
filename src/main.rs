use enigo::{Enigo, Keyboard, Settings};
use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ComboBoxText, Label,
    Orientation, ScrolledWindow, TextView,
};
use serialport::{DataBits, FlowControl, Parity, SerialPort, StopBits};
use std::io::ErrorKind;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

const APP_ID: &str = "hu.nandi.SerialToKey";
const READ_TIMEOUT: Duration = Duration::from_millis(40);
const MAX_SCAN_BYTES: usize = 64 * 1024;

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
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    let (command_tx, command_rx) = mpsc::channel::<WorkerCommand>();
    let (event_tx, event_rx) = mpsc::channel::<WorkerEvent>();

    thread::Builder::new()
        .name("serialtokey-worker".into())
        .spawn(move || worker_loop(command_rx, event_tx))
        .expect("failed to start serial worker");

    let window = ApplicationWindow::builder()
        .application(app)
        .title("SerialToKey")
        .default_width(590)
        .default_height(540)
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
    for rate in ["9600", "19200", "38400", "57600", "115200"] {
        baud_combo.append_text(rate);
    }
    baud_combo.set_active(Some(0));
    baud_combo.set_hexpand(true);
    baud_row.append(&baud_label);
    baud_row.append(&baud_combo);
    root.append(&baud_row);

    let framing_row = GtkBox::new(Orientation::Horizontal, 8);
    let framing_label = Label::new(Some("Lezárás"));
    framing_label.set_width_chars(8);
    framing_label.set_xalign(0.0);
    let framing_combo = ComboBoxText::new();
    for mode in ["CR (\\r)", "LF (\\n)", "CRLF (\\r\\n)", "Idle timeout"] {
        framing_combo.append_text(mode);
    }
    framing_combo.set_active(Some(2));
    framing_combo.set_hexpand(true);
    framing_row.append(&framing_label);
    framing_row.append(&framing_combo);
    root.append(&framing_row);

    let append_enter = CheckButton::with_label("Enter küldése minden leolvasás után");
    append_enter.set_active(false);
    root.append(&append_enter);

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
    {
        let port_combo = port_combo.clone();
        refresh_button.connect_clicked(move |_| refresh_ports(&port_combo));
    }

    {
        let tx = command_tx.clone();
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

    {
        let tx = command_tx.clone();
        window.connect_close_request(move |_| {
            let _ = tx.send(WorkerCommand::Shutdown);
            glib::Propagation::Proceed
        });
    }

    window.present();
}

fn refresh_ports(combo: &ComboBoxText) {
    combo.remove_all();
    match serialport::available_ports() {
        Ok(mut ports) => {
            ports.sort_by(|a, b| a.port_name.cmp(&b.port_name));
            for port in ports {
                combo.append_text(&port.port_name);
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
