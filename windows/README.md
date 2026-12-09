# ScreenGuard for Windows

Part of [ScreenGuard](../README.md). Privacy screen for Windows 10/11 written in C# (.NET
Framework 4.8, WinForms). Download `ScreenGuard.exe` from the
[latest release](https://github.com/ahmedfahad04/screenguard/releases/latest) or use the copy in this folder.

A small, free, dependency-free utility. No installation is required.

## First run

1. Run `ScreenGuard.exe`.
2. In **"ScreenGuard – set your PIN"**, enter a 6-digit PIN twice and click **OK**.
3. ScreenGuard now runs from the system tray near the clock.

## Everyday use

| Action | How |
|---|---|
| Lock now | **Ctrl + Alt + L**, double-click the tray icon, or tray → *Lock screen now* |
| Unlock | 6-digit PIN, then Enter |
| Change idle time, blur or startup | Tray → *Settings…* |
| Change PIN | Tray → *Change PIN…* (needs the current PIN) |
| Quit | Tray → *Exit* (PIN required) |

## Settings

| Setting | Default | Range | Meaning |
|---|---|---|---|
| Lock after inactivity (minutes) | 5 | 1–120 | Idle time before the blur appears |
| Blur strength | 5 | 2–12 | Higher means more blurred |
| Start with Windows | On | On/Off | Adds or removes a user-level Run key (no admin needed) |

Settings and the PIN hash live in `%LOCALAPPDATA%\ScreenGuard\config.dat`. If you forget the
PIN, delete that file and restart; you will be asked for a new one (settings reset).

## Troubleshooting

| Problem | Fix |
|---|---|
| Ctrl+Alt+L does nothing | Another app owns the hotkey. Lock from the tray icon. |
| "Unknown publisher" warning | Expected: the exe is not code-signed. Use *More info → Run anyway*. |
| Overlay misses a second monitor | Apply display settings, then restart ScreenGuard. |
| "ScreenGuard is already running" | Only one instance is allowed. Use the existing tray icon. |

## Uninstall

Untick *Start with Windows* in Settings, choose tray → *Exit* (enter the PIN), then delete
`ScreenGuard.exe` and `%LOCALAPPDATA%\ScreenGuard`.

---

---

## Build from source

Run from this folder. Uses the C# compiler included with Windows:

```powershell
C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe /target:winexe /optimize+ /win32icon:ScreenGuard.ico /out:ScreenGuard.exe ^
    /r:System.dll /r:System.Drawing.dll /r:System.Windows.Forms.dll ScreenGuard.cs
```

## Files

```
windows/
├── README.md        <- this file
├── ScreenGuard.cs   <- source
├── ScreenGuard.exe  <- build
└── ScreenGuard.ico  <- app and tray icon
```
