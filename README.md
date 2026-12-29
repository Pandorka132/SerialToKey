# SerialToKey

Cross-platform serial barcode scanner to keyboard wedge, written in Rust with GTK4.

## Features

- Reads a USB-serial scanner such as the Datalogic QM2131 from a COM port or TTY.
- Configurable baud rate (default: 9600, 8 data bits, no parity, 1 stop bit).
- CR, LF, CRLF, or inter-character idle-time scan framing.
- Sends the complete scan as text to the currently focused application.
- Uses Enigo's text API, intended to send Unicode independently of the active keyboard layout.
- Optional Enter after each scan.
- No per-character artificial delay is added by the application.

## Linux build

Dependencies (Arch/CachyOS):

```sh
sudo pacman -S --needed gtk4 base-devel pkgconf
cargo build --release
```

Run:

```sh
cargo run --release
```

On Wayland, keyboard injection uses Enigo's libei backend through the XDG Desktop Portal. The desktop may ask you to grant keyboard/pointer control. The app deliberately does not fall back to XWayland-only injection on a Wayland session, because that would silently fail for native Wayland windows.

On X11, Enigo uses its native X11 backend.

## Windows build

Install MSYS2, open its **MINGW64** terminal, then install GTK4 and the MinGW toolchain:

```sh
pacman -S --needed mingw-w64-x86_64-gtk4 mingw-w64-x86_64-pkgconf mingw-w64-x86_64-toolchain
```

Install Rust with rustup on Windows and add the GNU target:

```powershell
rustup target add x86_64-pc-windows-gnu
```

Then, from the MINGW64 terminal in the project directory:

```sh
cargo build --release --target x86_64-pc-windows-gnu
```

Run `target/x86_64-pc-windows-gnu/release/serialtokey.exe` from the MINGW64 terminal so GTK4's DLLs are on PATH. The serial reader uses the native Windows COM port API through the serialport crate. Enigo uses Windows input injection.

## Scanner setup

For the Datalogic QM2131 USB-COM-STD setup:

- Interface: USB-COM-STD
- Serial settings: 9600 baud, 8 data bits, no parity, 1 stop bit, no flow control
- Global Prefix: configure @ in the scanner itself if desired
- Select the scanner's actual suffix/terminator in the app. CRLF mode is selected by default; it also accepts CR-only scanner suffixes.

The scanner's own prefix is passed through unchanged. This app does not add another @.

## Notes

- Keep the target application focused before scanning.
- On Linux Wayland, the compositor's permission prompt is part of the security model.
- The current build targets Linux and Windows; GTK4 must be installed on both systems.
