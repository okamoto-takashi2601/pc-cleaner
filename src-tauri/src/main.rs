#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cleaner;
mod memory;

use cleaner::{CatResult, Category, CATEGORIES};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::Mutex,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Settings {
    categories: Vec<String>,
    min_age_days: u64,
    auto_enabled: bool,
    interval_days: u64,
    last_run: u64,
    ram_auto: bool,
    ram_threshold: u32,
    lang: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            categories: vec!["temp".into(), "browser".into(), "thumbs".into()],
            min_age_days: 3,
            auto_enabled: false,
            interval_days: 7,
            last_run: 0,
            ram_auto: false,
            ram_threshold: 85,
            lang: String::new(),
        }
    }
}

struct AppState {
    settings: Mutex<Settings>,
    path: PathBuf,
}

struct TrayItems {
    open: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

fn tray_labels(lang: &str) -> (&'static str, &'static str) {
    if lang == "ja" { ("開く", "終了") } else { ("Mở", "Thoát") }
}

impl AppState {
    fn save(&self, s: &Settings) {
        let _ = fs::write(&self.path, serde_json::to_string_pretty(s).unwrap_or_default());
    }
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[tauri::command]
fn list_categories() -> &'static [Category] {
    CATEGORIES
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: Settings) {
    let mut cur = state.settings.lock().unwrap();
    let (last_run, lang) = (cur.last_run, cur.lang.clone());
    *cur = Settings { last_run, lang, ..settings };
    state.save(&cur);
}

#[tauri::command]
async fn scan(state: State<'_, AppState>) -> Result<Vec<CatResult>, String> {
    let s = state.settings.lock().unwrap().clone();
    thread::Builder::new()
        .spawn(move || cleaner::run(&s.categories, s.min_age_days, false))
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "scan failed".to_string())
}

#[tauri::command]
async fn clean(state: State<'_, AppState>) -> Result<Vec<CatResult>, String> {
    let s = state.settings.lock().unwrap().clone();
    let res = thread::Builder::new()
        .spawn(move || cleaner::run(&s.categories, s.min_age_days, true))
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "clean failed".to_string())?;
    let mut cur = state.settings.lock().unwrap();
    cur.last_run = now_secs();
    state.save(&cur);
    Ok(res)
}

#[tauri::command]
fn set_lang(app: AppHandle, state: State<AppState>, lang: String) {
    let mut cur = state.settings.lock().unwrap();
    cur.lang = lang.clone();
    state.save(&cur);
    let (open, quit) = tray_labels(&lang);
    let t = app.state::<TrayItems>();
    let _ = t.open.set_text(open);
    let _ = t.quit.set_text(quit);
}

#[tauri::command]
fn memory_status() -> memory::MemStatus {
    memory::status()
}

#[tauri::command]
async fn free_ram() -> Result<memory::TrimResult, String> {
    thread::Builder::new()
        .spawn(memory::trim)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "trim failed".to_string())
}

#[tauri::command]
fn get_autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let m = app.autolaunch();
    if enabled { m.enable() } else { m.disable() }.map_err(|e| e.to_string())
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("PC Cleaner")
        .inner_size(460.0, 660.0)
        .resizable(false)
        .build();
}

fn spawn_scheduler(app: AppHandle) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(60));
        let mut last_ram_trim = Instant::now() - Duration::from_secs(600);
        let mut last_disk_check = Instant::now() - Duration::from_secs(1800);
        loop {
            let state = app.state::<AppState>();
            let (ram_due, disk_due) = {
                let s = state.settings.lock().unwrap();
                (
                    s.ram_auto && memory::status().percent >= s.ram_threshold && last_ram_trim.elapsed() >= Duration::from_secs(600),
                    s.auto_enabled
                        && last_disk_check.elapsed() >= Duration::from_secs(1800)
                        && now_secs().saturating_sub(s.last_run) >= s.interval_days * 86400,
                )
            };
            if ram_due {
                memory::trim();
                last_ram_trim = Instant::now();
            }
            if disk_due {
                last_disk_check = Instant::now();
                let s = state.settings.lock().unwrap().clone();
                let ids: Vec<String> = s.categories.iter().filter(|c| *c != "recycle").cloned().collect();
                cleaner::run(&ids, s.min_age_days, true);
                let mut cur = state.settings.lock().unwrap();
                cur.last_run = now_secs();
                state.save(&cur);
            }
            if app.get_webview_window("main").is_none() {
                memory::trim_self();
            }
            thread::sleep(Duration::from_secs(60));
        }
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .invoke_handler(tauri::generate_handler![
            list_categories,
            get_settings,
            save_settings,
            scan,
            clean,
            get_autostart,
            set_autostart,
            set_lang,
            memory_status,
            free_ram
        ])
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            fs::create_dir_all(&dir)?;
            let path = dir.join("settings.json");
            let settings = fs::read_to_string(&path)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default();
            let settings: Settings = settings;
            let (open_label, quit_label) = tray_labels(&settings.lang);
            app.manage(AppState { settings: Mutex::new(settings), path });

            let open = MenuItem::with_id(app, "open", open_label, true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", quit_label, true, None::<&str>)?;
            app.manage(TrayItems { open: open.clone(), quit: quit.clone() });
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("PC Cleaner")
                .menu(&Menu::with_items(app, &[&open, &quit])?)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "open" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;

            if !std::env::args().any(|a| a == "--minimized") {
                show_main(app.handle());
            }
            spawn_scheduler(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build app")
        .run(|_, ev| {
            if let RunEvent::ExitRequested { api, code: None, .. } = ev {
                api.prevent_exit();
            }
        });
}
