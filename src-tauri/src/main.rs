// Kein Konsolenfenster im Release-Build
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autoplay;
mod drives;
mod localpath;
mod monitor;
mod native;
mod settings;
mod stickfolder;

use monitor::{Core, Shared};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::window::Color;
use tauri::{Manager, State, Theme, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

const TITLE: &str = "PortPilot";


// settings.json liegt neben der .exe (portable) bzw. im Projektordner (Entwicklung).
fn settings_file() -> PathBuf {
    let base = if cfg!(debug_assertions) {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
    } else {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(PathBuf::from))
            .unwrap_or_default()
    };
    base.join("settings.json")
}


/// Prüft beim Programmstart, ob USB-Datenträger angeschlossen sind.
/// Gibt `true` zurück, wenn kein USB-Datenträger gefunden wurde oder der Benutzer fortfahren möchte.
/// Gibt `false` zurück, wenn der Benutzer den Vorgang abbricht.
fn check_drives() -> bool {
    loop {
        let drives = drives::scan();
        let Some(first) = drives.first() else {
            return true;
        };
        let message = format!(
            "USB-Datenträger erkannt: {first}\n\n\
             Bitte sicherstellen, dass kein wichtiger Datenträger angeschlossen ist, \
             da dieser beschrieben werden könnte.\n\n\
             Entfernen Sie zunächst alle USB-Datenträger \
             und klicken dann auf 'Ja', um fortzufahren.\n\n\
             Möchten Sie fortfahren?"
        );
        if !native::ask_yes_no("USB-Check", &message) {
            return false;
        }
    }
}

// ---------- Design ----------

// "system" folgt Windows, "light" bzw. "dark" erzwingt hell oder dunkel
fn to_theme(theme: &str) -> Option<Theme> {
    match theme {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    }
}

/// Wendet das gewählte Design (Theme) an.
/// Aktualisiert sowohl die Einstellungen als auch das aktuelle Fenster.
fn apply_theme(core: &Core, theme: &str) {
    let theme = if matches!(theme, "light" | "dark") { theme } else { "system" };
    core.lock().settings.theme = theme.to_string();
    if let Some(win) = core.app.get_webview_window("main") {
        let _ = win.set_theme(to_theme(theme));
    }
}

// ---------- Befehle für die Oberfläche ----------

#[tauri::command]
fn init(core: State<'_, Shared>) -> Value {
    let inner = core.lock();
    json!({
        "version": core.app.package_info().version.to_string(),
        "settings": inner.settings,
        "slots": inner.slots,
    })
}

#[tauri::command]
fn update_settings(core: State<'_, Shared>, partial: Map<String, Value>) {
    let mut inner = core.lock();
    inner.settings.apply(&partial);
    inner.sync_autoplay();
}

#[tauri::command]
fn validate_stick_folder(value: String) -> Option<String> {
    stickfolder::validate_stick_folder(&value)
}

// async: läuft nicht im Hauptthread, daher darf der Dialog hier blockieren
#[tauri::command]
async fn select_folder(core: State<'_, Shared>) -> Result<Option<String>, ()> {
    let mut dialog = core.app.dialog().file();
    if let Some(win) = core.app.get_webview_window("main") {
        dialog = dialog.set_parent(&win);
    }
    Ok(dialog
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.display().to_string()))
}

// Setzt das Design (Theme) des Programms.
#[tauri::command]
fn set_theme(core: State<'_, Shared>, theme: String) {
    apply_theme(&core, &theme);
}
// Wählt die Quelle aus; eine laufende Überwachung wird gestoppt.
#[tauri::command]
fn set_source(core: State<'_, Shared>, index: usize) {
    monitor::stop_monitoring(&core);
    core.lock().settings.set("selected-source", &index.into());
}

#[tauri::command]
fn start(core: State<'_, Shared>) {
    monitor::start_monitoring(&core);
}

#[tauri::command]
fn stop(core: State<'_, Shared>) {
    monitor::stop_monitoring(&core);
}

/// Daten für den Info-Dialog der Oberfläche.
#[tauri::command]
fn info(core: State<'_, Shared>) -> Value {
    let pkg = core.app.package_info();
    // Tauri übernimmt "bundle.copyright" nicht in die Laufzeit-Konfiguration (immer None),
    // daher direkt aus der beim Kompilieren eingebetteten tauri.conf.json lesen.
    let conf: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap_or_default();
    let copyright = conf["bundle"]["copyright"].as_str().unwrap_or_default();
    let copyright = copyright.trim_start_matches("Copyright").trim().to_string();
    let repository = env!("CARGO_PKG_REPOSITORY");
    json!({
        "name": pkg.name,
        "version": pkg.version.to_string(),
        "description": pkg.description,
        "license": env!("CARGO_PKG_LICENSE"),
        "copyright": copyright,
        "repository": if repository.is_empty() { Value::Null } else { repository.into() },
        "tauri": tauri::VERSION,
        "webview": tauri::webview_version().ok(),
    })
}

/// Öffnet die Projektseite aus dem Info-Dialog im Standardbrowser.
/// Andere Adressen werden ignoriert, damit über diesen Befehl nichts Beliebiges gestartet werden kann.
#[tauri::command]
fn open_url(url: String) {
    let repository = env!("CARGO_PKG_REPOSITORY");
    if !repository.is_empty() && url == repository {
        let _ = std::process::Command::new("explorer.exe").arg(url).spawn();
    }
}

// ---------- Programmstart ----------

fn main() {
    if !native::acquire_single_instance() {
        native::show_error("Fehler", "Anwendung läuft bereits.");
        native::focus_existing_window(TITLE);
        return;
    }
    drives::suppress_error_dialogs();
    if !check_drives() {
        return;
    }

    let settings_file = settings_file();
    let settings = settings::load(&settings_file);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            init,
            update_settings,
            validate_stick_folder,
            select_folder,
            set_theme,
            set_source,
            start,
            stop,
            info,
            open_url
        ])
        .setup(move |app| {
            let theme = settings.theme.clone();
            let core: Shared = Arc::new(Core::new(app.handle().clone(), settings_file, settings));
            app.manage(core.clone());

            let win = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title(TITLE)
                .inner_size(850.0, 760.0)
                .resizable(false)
                .maximizable(false)
                .theme(to_theme(&theme))
                .visible(false)
                .build()?;
            // Hintergrund passend zum Design, damit beim Start nichts aufblitzt
            let dark = win.theme().map(|t| t == Theme::Dark).unwrap_or(false);
            let bg = if dark { Color(0x15, 0x17, 0x1c, 255) } else { Color(0xf3, 0xf4, 0xf7, 255) };
            let _ = win.set_background_color(Some(bg));
            win.show()?;
            apply_theme(&core, &theme);

            drives::watch(move |drives| monitor::monitor_tick(&core, drives));
            Ok(())
        })
        .on_window_event(|window, event| {
            let WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };
            let core = window.state::<Shared>();
            let copying = {
                let inner = core.lock();
                if let Err(err) = settings::save(&core.settings_file, &inner.settings) {
                    eprintln!("settings.json nicht speicherbar: {err}");
                }
                inner.is_copying()
            };
            if copying {
                api.prevent_close();
                core.show_message(
                    MessageDialogKind::Warning,
                    "Kopiervorgang läuft",
                    "Der Kopiervorgang läuft noch. Bitte schließen Sie das Programm erst, \
                     wenn er abgeschlossen ist.",
                );
                return;
            }
            monitor::stop_monitoring(&core);
        })
        .run(tauri::generate_context!())
        .expect("Fehler beim Starten von PortPilot");
}
