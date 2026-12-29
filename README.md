# SerialToKey

Cross-platform serial barcode scanner to keyboard wedge, written in Rust with GTK4.

## Languages

The application interface is available in **Hungarian and English**. Choose the language from the selector at the top of the window; the selection is saved in the per-user settings and restored on the next launch. The Windows system-tray menu and update confirmation switch languages immediately as well.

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

## Windows installation

Download and run **SerialToKey-Setup.exe** from the latest [GitHub Release](https://github.com/Pandorka132/SerialToKey/releases/latest). The installer places the application under your user profile, bundles GTK4 and its runtime DLLs, creates a Start menu shortcut, and does not require administrator privileges. The application starts without a Command Prompt window.

Alternatively, install and manage SerialToKey with [Chocolatey](https://community.chocolatey.org/packages/serialtokey) from an elevated PowerShell:

```powershell
choco install serialtokey -y
choco upgrade serialtokey -y
choco uninstall serialtokey -y
```

Each versioned GitHub Release automatically builds and submits a checksum-pinned Chocolatey package. New community packages and updates are subject to Chocolatey moderation. The Chocolatey package uses the same per-user Inno Setup installation and preserves the application's settings during upgrades.

On Windows, closing the main window hides SerialToKey in the system tray. Use the tray menu to reopen it, check for updates, or exit. In the application, enable **Start with Windows / Indítás a Windowszal** to start it minimized to the tray after sign-in. **Connect automatically on startup / Automatikus csatlakozás induláskor** reconnects to the saved COM port as well.

The tray menu's **Check for updates / Frissítések keresése** action runs `choco upgrade serialtokey -y` with a Windows administrator approval prompt. Chocolatey checks the package feed and installs an update when one is available. The Chocolatey package runs the SHA-256-pinned GitHub Release installer; settings are kept across updates. This update action requires Chocolatey to be installed.

## Windows build from source

The Windows build uses the **MSYS2 UCRT64** environment. Install GTK4 and the MinGW toolchain there:

```sh
pacman -S --needed mingw-w64-ucrt-x86_64-gtk4 mingw-w64-ucrt-x86_64-pkgconf mingw-w64-ucrt-x86_64-toolchain
```

Install Rust with rustup on Windows and add the GNU target:

```powershell
rustup target add x86_64-pc-windows-gnu
```

Then, from the UCRT64 terminal in the project directory:

```sh
cargo build --release --target x86_64-pc-windows-gnu
```

The build workflow bundles the non-system DLL dependencies from the UCRT64 runtime and compiles the Inno Setup installer. The serial reader uses the native Windows COM port API through the serialport crate. Enigo uses Windows input injection.

## Scanner setup

For the Datalogic QM2131 USB-COM-STD setup:

- Interface: USB-COM-STD
- Serial settings: 9600 baud, 8 data bits, no parity, 1 stop bit, no flow control
- Global Prefix: configure @ in the scanner itself if desired
- Select the scanner's actual suffix/terminator in the app. CRLF mode is selected by default; it also accepts CR-only scanner suffixes.

The scanner's own prefix is passed through unchanged. This app does not add another @.

## Settings

SerialToKey saves the selected COM/TTY port, baud rate, framing mode, Enter suffix, automatic connection, and Windows startup preference in the operating system's per-user application configuration directory. Settings are not stored beside the executable and survive application updates.

## Notes

- On Linux Wayland, the compositor's permission prompt is part of the security model.
- Linux builds use the system GTK4 installation. The Windows installer includes the GTK4 runtime DLL dependencies.
