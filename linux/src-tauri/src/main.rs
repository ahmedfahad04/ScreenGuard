// ScreenGuard Linux (Tauri v2 + X11)
// Privacy screen: blurs the desktop and asks for a 6-digit PIN when idle.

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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub idle_minutes: u64,
    pub blur_radius: u32,
    pub start_at_login: bool,
    pub pin_salt: String,
    pub pin_hash: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            idle_minutes: 5,
            blur_radius: 8,
            start_at_login: true,
            pin_salt: String::new(),
            pin_hash: String::new(),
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

fn get_idle_ms() -> u64 {
    if let Ok((conn, screen_num)) = x11rb::connect(None) {
        if let Some(root) = conn.setup().roots.get(screen_num) {
            if let Ok(reply) = conn
                .screensaver_query_info(root.root)
                .and_then(|cookie| cookie.reply())
            {
                return reply.ms_since_user_input as u64;
            }
        }
    }
    0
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
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn setup_pin(state: State<'_, AppState>, pin: String) -> Result<(), String> {
    if !is_valid_pin(&pin) {
        return Err("PIN must be exactly 6 digits".into());
    }
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let salt_hex = hex::encode(salt);
    let hash = hash_pin(&pin, &salt_hex)?;
    let mut settings = state.settings.lock().unwrap();
    settings.pin_salt = salt_hex;
    settings.pin_hash = hash;
    persist(&state, &settings)?;
    drop(settings);
    let start = state.settings.lock().unwrap().start_at_login;
    set_autostart(start)?;
    Ok(())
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
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let salt_hex = hex::encode(salt);
    let hash = hash_pin(&new_pin, &salt_hex)?;
    let mut settings = state.settings.lock().unwrap();
    settings.pin_salt = salt_hex;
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
        persist(&state, &current)?;
    }
    set_autostart(settings.start_at_login)?;
    Ok(())
}

#[tauri::command]
fn lock_now(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if state.locked.load(Ordering::SeqCst) {
        return Ok(());
    }
    let radius = state.settings.lock().unwrap().blur_radius;
    let screens = Screen::all().map_err(|e| e.to_string())?;
    let screen = screens.first().ok_or_else(|| "no screen found".to_string())?;
    let image = screen.capture().map_err(|e| e.to_string())?;
    let blurred = blur(&image, radius as f32);
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(blurred)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let data_url = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&png)
    );
    *state.background.lock().unwrap() = Some(data_url);
    *state.failures.lock().unwrap() = 0;
    state.locked.store(true, Ordering::SeqCst);

    if let Some(window) = app.get_webview_window("lock") {
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
    }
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
                .inner_size(430.0, 470.0)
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
                if !state.locked.load(Ordering::SeqCst) && idle >= threshold {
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
