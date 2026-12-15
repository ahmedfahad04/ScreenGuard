# ScreenGuard for Linux (X11)

Linux port of the Windows ScreenGuard privacy tool. It keeps your applications running but
covers the desktop with a **blurred snapshot** when you walk away, and only unlocks with a
**6-digit PIN**.

This is a **Tauri v2** app: the backend is Rust, the UI is plain HTML/CSS/JS (no frontend
framework or bundler required). The current implementation is for **X11 only**.

> **Wayland: best effort.** On Wayland the app runs through XWayland (it sets
> `GDK_BACKEND=x11` automatically) so the fullscreen always-on-top lock window is honoured.
> Idle time comes from GNOME's Mutter idle monitor (or KDE's ScreenSaver service) over D-Bus,
> and the background comes from `grim`, `spectacle` or `gnome-screenshot` (install one; if none
> works you get a dark background instead of a blur). Limits: Wayland has no standard
> secure-lock API for normal apps, so this is a privacy overlay, not a real session lock; the
> Ctrl+Alt+L global hotkey does not work under XWayland (use the tray menu); and the
> screenshot tool may flash or prompt once. Check your session with `echo "$XDG_SESSION_TYPE"`.

---

## Features on X11

- Idle detection via the X11 ScreenSaver extension (`GetLastInputInfo` equivalent).
- Full-screen, always-on-top, undecorated lock window covering all screens.
- Background is a real blurred screenshot (Gaussian blur via the `image` crate).
- 6-digit PIN stored as a salted PBKDF2-SHA256 hash (20,000 iterations).
- Global hotkey **Ctrl+Alt+L** to lock manually.
- System-tray menu: Lock now, Settings, Quit.
- Quit also requires the PIN, so nobody can silently disable protection.
- Five failed PIN attempts trigger a 30-second cooldown.
- Optional “start with Linux” via `~/.config/autostart/screenguard.desktop`.
- Settings and PIN hash live in `~/.config/screenguard/config.json` (or `$XDG_CONFIG_HOME`).

---

## Project layout

```
linux/
├── README.md              <- this file
├── package.json           <- Tauri CLI helper
├── web/                   <- frontend (static)
│   ├── index.html         <- hidden main window
│   ├── lock.html          <- blurred lock screen + PIN box
│   ├── settings.html      <- settings / first-run PIN creation
│   ├── quit.html          <- PIN prompt before quitting
│   └── js/api.js          <- Tauri IPC wrapper
└── src-tauri/
    ├── Cargo.toml
    ├── build.rs
    ├── tauri.conf.json
    ├── capabilities/default.json
    ├── icons/
    └── src/main.rs        <- Rust backend
```

---

## Build dependencies (Ubuntu/Debian example)

```bash
sudo apt update
sudo apt install -y build-essential curl wget file \
    libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
    librsvg2-dev libxdo-dev pkg-config
```

Install Rust if needed:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env
```

Install the Tauri CLI (either method):

```bash
# Option A (npm)
npm install

# Option B (cargo)
cargo install tauri-cli
```

## Build

From the `linux` directory:

```bash
# with npm-installed CLI
npm run tauri build

# or with cargo-installed CLI
cd src-tauri && cargo tauri build
```

Finished packages appear in `src-tauri/target/release/bundle/`
(`.deb` and `.AppImage` by default).

For user distribution, use the Linux release workflow in `../.github/workflows/linux.yml`.
It builds both packages on Ubuntu and uploads them as downloadable workflow artifacts.
The `.deb` is intended for Debian/Ubuntu based systems; the AppImage is more portable but
still depends on compatible system libraries and a working X11 session.

For development:

```bash
npm run tauri dev
```

---

## First run

1. Launch the app. It starts hidden with only a tray icon.
2. On first run the **Settings** window opens automatically.
3. Create and confirm a 6-digit PIN, then click **Save PIN**.
4. Adjust idle minutes / blur strength if desired and click **Save settings**.

From then on:

- Leave the PC idle for the configured time → blurred lock screen appears.
- Press **Ctrl+Alt+L** or use the tray icon to lock manually.
- Enter the PIN to unlock.
- Tray → **Quit…** asks for the PIN before exiting.

---

## Settings reference

| Setting                         | Default | Range  | Meaning                                             |
| ------------------------------- | ------- | ------ | --------------------------------------------------- |
| Lock after inactivity (minutes) | 5       | 1–120 | Idle time before the overlay appears.               |
| Blur strength                   | 8       | 2–20  | Gaussian blur sigma applied to the captured screen. |
| Lock screen title               | Screen locked | up to 60 chars | Heading shown on the lock screen. |
| Start with Linux                | On      | On/Off | Creates/removes an autostart `.desktop` entry.    |

Config file: `~/.config/screenguard/config.json`

```json
{
  "idle_minutes": 5,
  "blur_radius": 8,
  "start_at_login": true,
  "pin_salt": "<hex>",
  "pin_hash": "<hex>"
}
```

If you forget the PIN, delete this file and restart the app — you will be asked to create a
new one (all settings reset).

---

## Security notes

- The PIN is never stored in plain text: a random 16-byte salt plus PBKDF2-SHA256
  (20,000 iterations, 32-byte output) is written to the config file.
- The lock window is fullscreen, always-on-top, undecorated, and hidden from the taskbar.
- This is a **privacy screen**, not disk encryption or a replacement for your Linux
  password/lock screen. A local administrator can still kill the process. Use full-disk
  encryption and a real session lock for stronger protection.
- Do not use this on a machine where you cannot tolerate a third-party app capturing the
  screen: the screenshot is processed only in memory and never written to disk.

# with npm-installed CLI

npm run tauri build

# or with cargo-installed CLI

cd src-tauri && cargo tauri build

---

## Known limitations

- **Wayland:** best effort only (see the note at the top). Use the desktop's native session
  lock if you need real security.
- Multi-monitor layouts are captured through the primary X11 screen; a composite layout
  spanning monitors may be captured differently depending on the X server.
- The blurred background is a snapshot taken at lock time; changes behind it are hidden.

---

## Uninstall

1. Tray → Quit… → enter PIN.
2. Delete the installed package (`sudo apt remove screenguard` or remove the AppImage).
3. Remove `~/.config/screenguard` and `~/.config/autostart/screenguard.desktop`.
