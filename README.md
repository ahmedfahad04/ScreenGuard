# ScreenGuard — privacy screen for Windows

A small, free, dependency-free utility that locks **only the screen** when you step away.
Your Windows session stays logged in and your applications keep running — the desktop is
simply covered by a blurred, PIN-protected overlay.

## Linux

A Linux port is available in [`linux/`](linux/README.md). It currently supports **X11 only**.
Wayland does not provide the desktop-wide idle detection, screenshot access, and secure
overlay control this custom PIN lock requires, so do not rely on this app in a Wayland
session. For Wayland, use the desktop's built-in session lock. Linux `.deb` and AppImage
packages can be built from the tagged GitHub Actions workflow described in the Linux guide.

---

## Files

| Item               | Location                                                                            |
| ------------------ | ----------------------------------------------------------------------------------- |
| Program            | `C:\Users\ahmed.fahad\AppData\Local\Programs\ScreenGuard\ScreenGuard.exe`         |
| Source code        | `C:\Users\ahmed.fahad\AppData\Local\Programs\ScreenGuard\ScreenGuard.cs`          |
| This manual        | `C:\Users\ahmed.fahad\AppData\Local\Programs\ScreenGuard\README.md`               |
| Settings / PIN     | `C:\Users\ahmed.fahad\AppData\Local\ScreenGuard\config.dat`                       |
| Start with Windows | Registry: `HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Run` → `ScreenGuard` |

No installation is required. The `.exe` is self-contained and needs only the .NET Framework
4.8 that is already part of Windows 10/11.

---

## First run (one time)

1. Double-click `ScreenGuard.exe`.
   Windows SmartScreen may warn that the app is unsigned (it was compiled locally). Choose
   **More info → Run anyway**.
2. The window **“ScreenGuard – set your PIN”** appears.
3. Type a **6-digit PIN**, type it again to confirm, and click **OK**.
4. The window closes and ScreenGuard runs from a small icon in the system tray (near the clock).

Your PIN is required to unlock, to change settings that involve the PIN, and to exit the app.

---

## Everyday use

### Automatic lock

After **5 minutes** (default) of no mouse or keyboard activity, ScreenGuard:

- captures the current screen,
- blurs it heavily,
- covers all monitors with a darkened, always-on-top copy,
- asks for your 6-digit PIN.

Your programs continue running behind the overlay. Nothing is saved to disk — the blurred
image exists only in memory.

### Manual lock

- Press **Ctrl + Alt + L**, or
- **double-click** the tray icon, or
- right-click the tray icon → **Lock screen now**.

### Unlock

Type your 6-digit PIN into the box and press **Enter** or click **Unlock**.
After **5 wrong attempts**, unlocking is paused for **30 seconds**.

---

## Tray menu

Right-click the ScreenGuard icon in the system tray:

| Menu item                              | What it does                                                     |
| -------------------------------------- | ---------------------------------------------------------------- |
| **Lock screen now (Ctrl+Alt+L)** | Locks immediately.                                               |
| **Settings…**                   | Opens the settings window (see below).                           |
| **Change PIN…**                 | Requires current PIN, then a new 6-digit PIN twice.              |
| **Exit**                         | Requires your PIN so nobody can silently disable the protection. |

---

## Settings

Open **Settings…** from the tray menu.

| Setting                         | Default | Range  | Meaning                                                                                     |
| ------------------------------- | ------- | ------ | ------------------------------------------------------------------------------------------- |
| Lock after inactivity (minutes) | 5       | 1–120 | Minutes of mouse/keyboard inactivity before the blur appears.                               |
| Blur strength                   | 5       | 2–12  | Higher = more blurred. The screen is downscaled by this factor and smoothly enlarged again. |
| Start with Windows              | On      | On/Off | Adds/removes `ScreenGuard` from your user-level Run key. No admin rights needed.          |

Changes are saved when you click **Save**.

---

## PIN and security notes

- The PIN is **exactly 6 digits**. Only numeric keys are accepted.
- It is **never stored as plain text**. ScreenGuard generates a random 16-byte salt and
  stores a 32-byte PBKDF2-SHA1 hash (20,000 iterations) in `config.dat`.
- The overlay is topmost, hides the taskbar/cursor view, ignores Alt+F4 while locked, and
  keeps pulling focus back to the PIN box.
- Changing the PIN requires the current PIN. Exiting requires the PIN.
- **This is a privacy screen, not encryption.** A determined person with local admin access
  could still end the process from Task Manager. For full protection also use Windows
  sign-in (Win+L), BitLocker, and a supervisor password where appropriate.

---

## config.dat (advanced)

The settings file is plain text, one `key=value` per line:

```text
IdleMinutes=5
BlurRadius=5
StartWithWindows=1
Salt=<base64>
Hash=<base64>
```

- Prefer changing settings through **Settings…** in the tray menu.
- If you forget your PIN, delete `config.dat` and restart ScreenGuard — you will be asked to
  create a new PIN. (All settings reset to defaults.)
- Do not edit `Salt` or `Hash` by hand unless you know what you are doing.

---

## Run at startup / stop running at startup

- Set **Start with Windows** in Settings, or
- manually add/remove this registry value:

```
HKEY_CURRENT_USER\SOFTWARE\Microsoft\Windows\CurrentVersion\Run
  Name:  ScreenGuard
  Type:  REG_SZ
  Data:  "C:\Users\ahmed.fahad\AppData\Local\Programs\ScreenGuard\ScreenGuard.exe"
```

---

## Uninstall

1. Right-click tray icon → **Settings…** → uncheck **Start with Windows** → **Save**.
2. Right-click tray icon → **Exit** and enter your PIN.
3. Delete `C:\Users\ahmed.fahad\AppData\Local\Programs\ScreenGuard`.
4. Delete `C:\Users\ahmed.fahad\AppData\Local\ScreenGuard`.

---

## Troubleshooting

| Problem                                      | Fix                                                                                                               |
| -------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| Ctrl+Alt+L does nothing                      | Another app claimed the hotkey. Use the tray icon to lock instead.                                                |
| App disappears after a few seconds           | Check `%LOCALAPPDATA%\ScreenGuard\config.dat` exists. If it is corrupted, delete it and set a new PIN.          |
| Windows warns “unknown publisher”          | Expected — the app was compiled locally and is not code-signed. Use **More info → Run anyway**.           |
| Lock overlay does not cover a second monitor | ScreenGuard uses Windows’ virtual screen bounds; make sure display settings are applied and restart ScreenGuard. |
| Wrong PIN too many times                     | Wait 30 seconds; the counter resets automatically.                                                                |
| “ScreenGuard is already running”           | Only one instance is allowed. Look for the existing tray icon instead of starting a second copy.                  |
| Want a different delay                       | Tray → Settings… → change “Lock after inactivity (minutes)”.                                                 |

---

## Build from source

The program was compiled with the .NET Framework C# compiler included with Windows:

```powershell
csc /target:winexe /optimize+ /out:ScreenGuard.exe ^
    /r:System.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll ^
    ScreenGuard.cs
```

(Use the 64-bit compiler at
`C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe`.)

---

## Quick reference

| Action                  | How                                  |
| ----------------------- | ------------------------------------ |
| Lock now                | Ctrl+Alt+L or double-click tray icon |
| Unlock                  | 6-digit PIN + Enter                  |
| Change idle time / blur | Tray → Settings…                   |
| Change PIN              | Tray → Change PIN…                 |
| Quit                    | Tray → Exit (PIN required)          |
