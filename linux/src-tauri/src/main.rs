// ScreenGuard Linux (Tauri v2, X11 and best-effort Wayland)
// Privacy screen: blurs the desktop and asks for a PIN when idle.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use dirs::config_dir;
use image::imageops::blur;
use rand::RngCore;
use screenshots::Screen;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use x11rb::connection::Connection;
use x11rb::protocol::screensaver::ConnectionExt as ScreensaverExt;

const PBKDF2_ROUNDS: u32 = 20_000;
const DEFAULT_LOCK_TITLE: &str = "Screen locked";
const MAX_LOCK_TITLE_CHARS: usize = 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub idle_minutes: u64,
    pub blur_radius: u32,
    pub start_at_login: bool,
    pub pin_salt: String,
    pub pin_hash: String,
    pub lock_title: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            idle_minutes: 5,
            blur_radius: 8,
            start_at_login: true,
            pin_salt: String::new(),
            pin_hash: String::new(),
            lock_title: DEFAULT_LOCK_TITLE.to_string(),
        }
    }
}

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub locked: AtomicBool,
    pub background: Mutex<Option<String>>,
    pub failures: Mutex<u32>,
    pub config_path: PathBuf,
}

fn settings_path() -> PathBuf {
    let base = config_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("screenguard");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.json")
}

fn load_settings(path: &PathBuf) -> Settings {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

fn persist(state: &AppState, settings: &Settings) -> Result<(), String> {
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&state.config_path, text).map_err(|e| e.to_string())
}

// Trims the custom lock-screen title, caps its length and falls back to the default when empty.
fn clean_lock_title(title: &str) -> String {
    let t: String = title.trim().chars().take(MAX_LOCK_TITLE_CHARS).collect();
    if t.is_empty() { DEFAULT_LOCK_TITLE.to_string() } else { t }
}

fn is_valid_pin(pin: &str) -> bool {
    pin.len() == 6 && pin.bytes().all(|b| b.is_ascii_digit())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn hash_pin(pin: &str, salt_hex: &str) -> Result<String, String> {
    let salt = hex::decode(salt_hex).map_err(|e| e.to_string())?;
    let mut out = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<Sha256>(pin.as_bytes(), &salt, PBKDF2_ROUNDS, &mut out);
    Ok(hex::encode(out))
}

fn verify_pin_string(settings: &Settings, pin: &str) -> bool {
    if settings.pin_hash.is_empty() || settings.pin_salt.is_empty() || !is_valid_pin(pin) {
        return false;
    }
    match hash_pin(pin, &settings.pin_salt) {
        Ok(hash) => constant_time_eq(hash.as_bytes(), settings.pin_hash.as_bytes()),
        Err(_) => false,
    }
}

fn set_autostart(enable: bool) -> Result<(), String> {
    let base = config_dir().ok_or_else(|| "could not find config directory".to_string())?;
    let dir = base.join("autostart");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("screenguard.desktop");
    if enable {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=ScreenGuard\nExec=\"{}\"\nHidden=false\nNoDisplay=false\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        );
        std::fs::write(&file, content).map_err(|e| e.to_string())?;
    } else if file.exists() {
        std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn is_wayland() -> bool {
    std::env::var("XDG_SESSION_TYPE").map(|v| v == "wayland").unwrap_or(false)
        || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

fn run_output(cmd: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

// Wayland: ask the compositor. GNOME (Mutter) exposes an idle monitor on D-Bus.
// KDE exposes the same through org.freedesktop.ScreenSaver.
fn wayland_idle_ms() -> Option<u64> {
    if let Some(out) = run_output(
        "busctl",
        &[
            "--user", "call", "org.gnome.Mutter.IdleMonitor",
            "/org/gnome/Mutter/IdleMonitor/Core",
            "org.gnome.Mutter.IdleMonitor", "GetIdletime",
        ],
    ) {
        // "t 12345"
        if let Some(v) = out.split_whitespace().nth(1).and_then(|n| n.parse().ok()) {
            return Some(v);
        }
    }
    if let Some(out) = run_output(
        "busctl",
        &[
            "--user", "call", "org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver",
            "org.freedesktop.ScreenSaver", "GetSessionIdleTime",
        ],
    ) {
        // "u 12" (seconds on KDE is reported in ms)
        return out.split_whitespace().nth(1).and_then(|n| n.parse().ok());
    }
    None
}

fn x11_idle_ms() -> u64 {
    if let Ok((conn, screen_num)) = x11rb::connect(None) {
        if let Some(root) = conn.setup().roots.get(screen_num) {
            if let Ok(cookie) = conn.screensaver_query_info(root.root) {
                if let Ok(reply) = cookie.reply() {
                    return reply.ms_since_user_input as u64;
                }
            }
        }
    }
    0
}

fn get_idle_ms() -> u64 {
    if is_wayland() {
        if let Some(ms) = wayland_idle_ms() {
            return ms;
        }
    }
    x11_idle_ms()
}

// Screen capture. On Wayland, apps cannot grab the screen directly, so we use
// whichever compositor screenshot tool is installed.
fn capture_screen() -> Result<image::RgbaImage, String> {
    if is_wayland() {
        let tmp = std::env::temp_dir().join(format!("screenguard-{}.png", std::process::id()));
        let path = tmp.to_string_lossy().to_string();
        let attempts: [(&str, Vec<&str>); 3] = [
            ("grim", vec![&path]),
            ("spectacle", vec!["-b", "-n", "-f", "-o", &path]),
            ("gnome-screenshot", vec!["-f", &path]),
        ];
        for (cmd, args) in attempts.iter() {
            let ok = std::process::Command::new(cmd)
                .args(args)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                let img = image::open(&tmp).map(|i| i.to_rgba8());
                let _ = std::fs::remove_file(&tmp);
                if let Ok(img) = img {
                    return Ok(img);
                }
            }
        }
        return Err("no Wayland screenshot tool worked (install grim, spectacle or gnome-screenshot)".into());
    }
    let screens = Screen::all().map_err(|e| e.to_string())?;
    let screen = screens.first().ok_or_else(|| "no screen found".to_string())?;
    let cap = screen.capture().map_err(|e| e.to_string())?;
    // `screenshots` uses an older `image` crate version; rebuild from raw bytes.
    let (w, h) = (cap.width(), cap.height());
    image::RgbaImage::from_raw(w, h, cap.into_raw()).ok_or_else(|| "bad capture buffer".to_string())
}

// Clears everything left in the lock webview (typed PIN, messages, lockout timer)
// and reloads the background. Runs on every lock and unlock so a previous PIN can
// never be pre-filled for the next session.
// Grab keyboard and pointer for the lock window so the Super key, Alt+Tab, hot corners
// and other shell shortcuts cannot reach the desktop while locked. With
// owner_events the lock window itself still receives the PIN keystrokes.
fn grab_input(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        use gtk::prelude::*;
        let Some(win) = handle.get_webview_window("lock") else { return };
        let Ok(gtk_win) = win.gtk_window() else { return };
        let Some(gdk_win) = gtk_win.window() else { return };
        let Some(seat) = gtk::gdk::Display::default().and_then(|d| d.default_seat()) else { return };
        let _ = seat.grab(&gdk_win, gtk::gdk::SeatCapabilities::ALL, true, None, None, None);
    });
}

fn release_input(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| {
        use gtk::prelude::*;
        if let Some(seat) = gtk::gdk::Display::default().and_then(|d| d.default_seat()) {
            seat.ungrab();
        }
    });
}

fn reset_lock_ui(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("lock") {
        let _ = window.eval("if (window.sgReset) window.sgReset();");
    }
}

#[tauri::command]
fn has_pin(state: State<'_, AppState>) -> bool {
    !state.settings.lock().unwrap().pin_hash.is_empty()
}

#[tauri::command]
fn get_failures(state: State<'_, AppState>) -> u32 {
    *state.failures.lock().unwrap()
}

#[tauri::command]
fn get_background(state: State<'_, AppState>) -> Option<String> {
    state.background.lock().unwrap().clone()
}

#[tauri::command]
fn get_lock_title(state: State<'_, AppState>) -> String {
    clean_lock_title(&state.settings.lock().unwrap().lock_title)
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

fn new_credentials(pin: &str) -> Result<(String, String), String> {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let salt_hex = hex::encode(salt);
    let hash = hash_pin(pin, &salt_hex)?;
    Ok((salt_hex, hash))
}

#[tauri::command]
fn setup_pin(state: State<'_, AppState>, pin: String) -> Result<(), String> {
    if !is_valid_pin(&pin) {
        return Err("PIN must be exactly 6 digits".into());
    }
    let (salt, hash) = new_credentials(&pin)?;
    let start = {
        let mut settings = state.settings.lock().unwrap();
        settings.pin_salt = salt;
        settings.pin_hash = hash;
        persist(&state, &settings)?;
        settings.start_at_login
    };
    set_autostart(start)
}

#[tauri::command]
fn verify_pin(state: State<'_, AppState>, pin: String) -> bool {
    let settings = state.settings.lock().unwrap().clone();
    verify_pin_string(&settings, &pin)
}

#[tauri::command]
fn change_pin(state: State<'_, AppState>, current: String, new_pin: String) -> Result<bool, String> {
    let settings = state.settings.lock().unwrap().clone();
    if !verify_pin_string(&settings, &current) {
        return Ok(false);
    }
    if !is_valid_pin(&new_pin) {
        return Err("PIN must be exactly 6 digits".into());
    }
    let (salt, hash) = new_credentials(&new_pin)?;
    let mut settings = state.settings.lock().unwrap();
    settings.pin_salt = salt;
    settings.pin_hash = hash;
    persist(&state, &settings)?;
    Ok(true)
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    {
        let mut current = state.settings.lock().unwrap();
        current.idle_minutes = settings.idle_minutes.max(1).min(120);
        current.blur_radius = settings.blur_radius.max(2).min(20);
        current.start_at_login = settings.start_at_login;
        current.lock_title = clean_lock_title(&settings.lock_title);
        persist(&state, &current)?;
    }
    set_autostart(settings.start_at_login)
}

#[tauri::command]
fn lock_now(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if state.locked.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let radius = state.settings.lock().unwrap().blur_radius;
    // If capture fails, still lock (with a dark background) rather than not lock.
    let blurred = capture_screen().ok().map(|img| {
        // Blur a downscaled copy for speed; the webview scales it back up.
        let (w, h) = (img.width(), img.height());
        let small = image::imageops::resize(&img, (w / 2).max(1), (h / 2).max(1), image::imageops::FilterType::Triangle);
        blur(&small, (radius as f32 / 2.0).max(1.0))
    });
    let data_url = match blurred {
        Some(b) => {
            let mut png = Vec::new();
            image::DynamicImage::ImageRgba8(b)
                .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            Some(format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(&png)
            ))
        }
        None => None,
    };
    *state.background.lock().unwrap() = data_url;
    *state.failures.lock().unwrap() = 0;
    state.locked.store(true, Ordering::SeqCst);

    reset_lock_ui(&app);
    if let Some(window) = app.get_webview_window("lock") {
        window.show().map_err(|e| e.to_string())?;
        let _ = window.set_fullscreen(true);
        let _ = window.set_always_on_top(true);
        window.set_focus().map_err(|e| e.to_string())?;
    }
    grab_input(&app);
    Ok(())
}

#[tauri::command]
fn unlock(app: AppHandle, state: State<'_, AppState>, pin: String) -> Result<bool, String> {
    let settings = state.settings.lock().unwrap().clone();
    if !verify_pin_string(&settings, &pin) {
        let mut failures = state.failures.lock().unwrap();
        *failures += 1;
        return Ok(false);
    }
    state.locked.store(false, Ordering::SeqCst);
    *state.failures.lock().unwrap() = 0;
    *state.background.lock().unwrap() = None;
    reset_lock_ui(&app);
    release_input(&app);
    if let Some(window) = app.get_webview_window("lock") {
        window.hide().map_err(|e| e.to_string())?;
    }
    Ok(true)
}

#[tauri::command]
fn exit_app(app: AppHandle) {
    app.exit(0);
}

fn main() {
    // Run through XWayland on Wayland sessions: fullscreen/always-on-top overlay
    // windows are honoured there, unlike native Wayland windows.
    if is_wayland() && std::env::var_os("DISPLAY").is_some() && std::env::var_os("GDK_BACKEND").is_none() {
        std::env::set_var("GDK_BACKEND", "x11");
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let path = settings_path();
            let settings = load_settings(&path);
            let first_run = settings.pin_hash.is_empty();

            app.manage(AppState {
                settings: Mutex::new(settings),
                locked: AtomicBool::new(false),
                background: Mutex::new(None),
                failures: Mutex::new(0),
                config_path: path,
            });

            WebviewWindowBuilder::new(app, "lock", WebviewUrl::App("lock.html".into()))
                .title("Screen locked")
                .decorations(false)
                .fullscreen(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .visible(false)
                .build()?;

            WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
                .title("ScreenGuard settings")
                .inner_size(430.0, 540.0)
                .resizable(false)
                .visible(false)
                .build()?;

            WebviewWindowBuilder::new(app, "quit", WebviewUrl::App("quit.html".into()))
                .title("Quit ScreenGuard")
                .inner_size(380.0, 200.0)
                .resizable(false)
                .visible(false)
                .build()?;

            let lock_item = MenuItem::with_id(app, "lock", "Lock now (Ctrl+Alt+L)", true, None::<&str>)?;
            let settings_item = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit…", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&lock_item, &settings_item, &quit_item])?;

            let icon = app
                .default_window_icon()
                .cloned()
                .ok_or_else(|| "app icon missing".to_string())?;
            let tray = TrayIconBuilder::new()
                .icon(icon)
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "lock" => {
                        let state = app.state::<AppState>();
                        let _ = lock_now(app.clone(), state);
                    }
                    "settings" => {
                        if let Some(window) = app.get_webview_window("settings") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => {
                        if let Some(window) = app.get_webview_window("quit") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    _ => {}
                })
                .build(app)?;
            app.manage(tray);

            app.global_shortcut().on_shortcut(
                "Ctrl+Alt+L",
                |app_handle, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        let state = app_handle.state::<AppState>();
                        let _ = lock_now(app_handle.clone(), state);
                    }
                },
            )?;

            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(800));
                let idle = get_idle_ms();
                let state = handle.state::<AppState>();
                let threshold = state.settings.lock().unwrap().idle_minutes * 60 * 1000;
                if state.locked.load(Ordering::SeqCst) {
                    // The window may not have been mapped yet on the first grab, and
                    // another client can break a grab; keep re-taking it while locked.
                    if let Some(window) = handle.get_webview_window("lock") {
                        let _ = window.set_always_on_top(true);
                    }
                    grab_input(&handle);
                } else if idle >= threshold {
                    let _ = lock_now(handle.clone(), state);
                }
            });

            if first_run {
                if let Some(window) = app.get_webview_window("settings") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            has_pin,
            get_failures,
            get_background,
            get_lock_title,
            get_settings,
            setup_pin,
            verify_pin,
            change_pin,
            save_settings,
            lock_now,
            unlock,
            exit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running ScreenGuard");
}
