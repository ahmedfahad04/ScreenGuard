<div align="center">

<img src="docs/logo.png" alt="ScreenGuard logo" width="128" height="128" />

# ScreenGuard

**A privacy screen that blurs and PIN-locks your display when you step away,<br>without logging you out or stopping your apps.**

[![Release](https://img.shields.io/github/v/release/ahmedfahad04/screenguard?style=flat-square&color=2d78c8)](https://github.com/ahmedfahad04/screenguard/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/ahmedfahad04/screenguard/total?style=flat-square&color=2d78c8)](https://github.com/ahmedfahad04/screenguard/releases)
[![License: MIT](https://img.shields.io/github/license/ahmedfahad04/screenguard?style=flat-square&color=2d78c8)](LICENSE)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?style=flat-square&logo=windows&logoColor=white)
![Linux X11](https://img.shields.io/badge/Linux-X11-FCC624?style=flat-square&logo=linux&logoColor=black)
![Linux Wayland](https://img.shields.io/badge/Linux-Wayland%3A%20experimental-orange?style=flat-square&logo=linux&logoColor=white)
![Tauri](https://img.shields.io/badge/Linux%20build-Tauri%20v2-24C8DB?style=flat-square&logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-1.92%2B-DEA584?style=flat-square&logo=rust&logoColor=black)
![C#](https://img.shields.io/badge/Windows%20build-C%23%20%2F%20.NET%204.8-512BD4?style=flat-square&logo=csharp&logoColor=white)

[Download](https://github.com/ahmedfahad04/screenguard/releases/latest) ·
[Windows guide](#windows) ·
[Linux guide](linux/README.md) ·
[Report a bug](https://github.com/ahmedfahad04/screenguard/issues)

</div>

---

## The problem

You step away from your desk for a minute. Maybe you're in an office, a classroom, a café or
a shared home. You have two bad choices:

- **Leave the screen on.** Anyone walking past can read your email, chats, code or documents.
- **Lock the session** (Win+L or the system lock screen). This is secure, but on many setups it
  suspends or disrupts long-running work such as downloads, builds, remote sessions,
  screen shares and video calls. You also have to type your full account password every time,
  so people skip it.

## Why ScreenGuard

ScreenGuard sits between those two. It is a **privacy screen**, not a session lock.
When you are idle, or when you press a hotkey, it covers the desktop with a **blurred snapshot of
what was on screen** and asks for a **6-digit PIN**. Your session stays signed in and everything
keeps running behind the overlay.

|  | Leave screen on | System lock (Win+L) | **ScreenGuard** |
|---|:---:|:---:|:---:|
| Hides what's on screen | No | Yes | **Yes (blurred)** |
| Apps keep running visibly in the background | Yes | Often interrupted | **Yes** |
| Quick to unlock | n/a | Full password | **6-digit PIN** |
| Locks automatically when idle | No | Setting-dependent | **Yes** |
| Can't be quit without the PIN | n/a | n/a | **Yes** |

## How it works

1. **Detect idle.** It polls the OS for time since the last keyboard or mouse input
   (`GetLastInputInfo` on Windows, the X11 ScreenSaver extension on Linux).
2. **Snapshot and blur.** It captures the screen in memory, blurs it, and shows it fullscreen
   and always-on-top, so you see a frosted version of your own desktop rather than a black void.
3. **Ask for the PIN.** Unlock with the PIN. Five wrong attempts trigger a 30-second cooldown.
4. **Leave no trace.** The screenshot is never written to disk, and the PIN field is wiped on
   every lock and unlock.

## Features

- Automatic lock after a configurable idle time (1 to 120 minutes)
- Instant lock with **Ctrl + Alt + L** or from the tray icon
- Real blurred screenshot background with adjustable strength
- 6-digit PIN stored only as a salted PBKDF2 hash, never in plain text
- Quitting the app requires the PIN, so nobody can silently switch it off
- Lives in the system tray and can start with your OS
- Small and dependency-light: a single `.exe` on Windows, a `.deb` on Linux

## Platform support

| Platform | Status | Package |
|---|---|---|
| **Windows 10 / 11** | Stable | `ScreenGuard.exe` (needs only the built-in .NET Framework 4.8) |
| **Linux, X11** | Stable | `.deb` (Debian / Ubuntu 24.04+, amd64) |
| **Linux, Wayland** | **Not ready (experimental)** | See [below](#wayland-is-not-ready) |

## Install

Grab the latest files from the [**Releases page**](https://github.com/ahmedfahad04/screenguard/releases/latest).

**Windows:** download `ScreenGuard.exe` and double-click it. SmartScreen may warn that the app is
unsigned (it is compiled locally); choose **More info → Run anyway**.

**Linux (Debian/Ubuntu):**

```bash
sudo apt install ./ScreenGuard_0.1.0_amd64.deb
```

Using `apt` rather than `dpkg -i` installs the required libraries automatically. Rust is **not**
needed to run it, only to build it. See the [Linux guide](linux/README.md) for details.

On first launch, set a 6-digit PIN. ScreenGuard then runs from the system tray.

---

## Wayland is not ready

**ScreenGuard does not properly support Wayland yet.** It works reliably on **X11** and on
**Windows**. On Wayland it is only a best-effort, untested experiment.

Wayland deliberately stops ordinary apps from doing the things a privacy lock needs. The
standard secure-lock protocol is not available to normal apps on GNOME, and global hotkeys and
screen capture are restricted. What the Linux build does there today:

- Runs through XWayland so the fullscreen overlay can be shown at all.
- Reads idle time from GNOME (Mutter) or KDE over D-Bus.
- Captures the screen with `grim`, `spectacle` or `gnome-screenshot` (the `.deb` recommends
  `gnome-screenshot`). If none works, the lock screen is dark instead of blurred.

What does **not** work or is not guaranteed on Wayland:

- The **Ctrl + Alt + L** hotkey (use the tray icon instead).
- A blurred background on every compositor.
- Real security: it is a visual overlay, not a compositor-level session lock.

If you are on Wayland, use your desktop's built-in lock screen, or log in with an **X11 session**
(on the login screen, choose "Ubuntu on Xorg" or similar). Check yours with
`echo $XDG_SESSION_TYPE`. Proper Wayland support is planned work, not a promise.

---

## Windows

A small, free, dependency-free utility. No installation is required.

### First run

1. Run `ScreenGuard.exe`.
2. In **"ScreenGuard – set your PIN"**, enter a 6-digit PIN twice and click **OK**.
3. ScreenGuard now runs from the system tray near the clock.

### Everyday use

| Action | How |
|---|---|
| Lock now | **Ctrl + Alt + L**, double-click the tray icon, or tray → *Lock screen now* |
| Unlock | 6-digit PIN, then Enter |
| Change idle time, blur or startup | Tray → *Settings…* |
| Change PIN | Tray → *Change PIN…* (needs the current PIN) |
| Quit | Tray → *Exit* (PIN required) |

### Settings

| Setting | Default | Range | Meaning |
|---|---|---|---|
| Lock after inactivity (minutes) | 5 | 1–120 | Idle time before the blur appears |
| Blur strength | 5 | 2–12 | Higher means more blurred |
| Start with Windows | On | On/Off | Adds or removes a user-level Run key (no admin needed) |

Settings and the PIN hash live in `%LOCALAPPDATA%\ScreenGuard\config.dat`. If you forget the
PIN, delete that file and restart; you will be asked for a new one (settings reset).

### Troubleshooting

| Problem | Fix |
|---|---|
| Ctrl+Alt+L does nothing | Another app owns the hotkey. Lock from the tray icon. |
| "Unknown publisher" warning | Expected: the exe is not code-signed. Use *More info → Run anyway*. |
| Overlay misses a second monitor | Apply display settings, then restart ScreenGuard. |
| "ScreenGuard is already running" | Only one instance is allowed. Use the existing tray icon. |

### Uninstall

Untick *Start with Windows* in Settings, choose tray → *Exit* (enter the PIN), then delete
`ScreenGuard.exe` and `%LOCALAPPDATA%\ScreenGuard`.

---

## Security notes

- The PIN is exactly 6 digits and is **never stored in plain text**: a random 16-byte salt plus a
  PBKDF2 hash (20,000 iterations) is saved to the config file.
- Changing the PIN or exiting the app both require the PIN.
- **This is a privacy screen, not encryption.** Someone with local admin access can still end the
  process, and a 6-digit PIN is not a strong password. For real protection, combine it with your
  OS sign-in lock, full-disk encryption and a strong account password.

## Build from source

**Windows** (uses the C# compiler included with Windows):

```powershell
C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /target:winexe /optimize+ /win32icon:ScreenGuard.ico /out:ScreenGuard.exe ^
    /r:System.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll ScreenGuard.cs
```

**Linux** (Rust 1.92+ and Node):

```bash
cd linux
npm install
npm run tauri build -- --bundles deb
```

The package appears in `linux/src-tauri/target/release/bundle/deb/`. Full prerequisites are in
the [Linux guide](linux/README.md).

## License

Released under the [MIT License](LICENSE).

## Repository layout

```
LICENSE            MIT license
ScreenGuard.cs     Windows source (C#, WinForms)
ScreenGuard.exe    Windows build
ScreenGuard.ico    Windows app and tray icon
docs/              Logo (SVG and PNG)
linux/             Linux port (Tauri v2 + Rust, HTML/CSS/JS UI)
.github/workflows  CI that builds the Linux packages on version tags
```
