// Überwachung der USB-Sticks und Kopiervorgänge (entspricht USBCopyApp).
use crate::localpath::{assert_local_path, check_local_path_syntax};
use crate::settings::Settings;
use crate::stickfolder::{is_link, resolve_stick_folder, validate_stick_folder};
use chrono::Local;
use serde::Serialize;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use std::{fs, io, thread};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

pub const MAX_STICKS: usize = 6;

// Ein Stick-Platz: Laufwerk und Status (grau|gelb|gruen|rot)
#[derive(Clone, Serialize)]
pub struct Slot {
    pub drive: String,
    pub status: &'static str,
}

pub struct Inner {
    pub settings: Settings,
    running: bool,
    running_stop: bool,
    source: String,
    already_seen: HashSet<String>,
    monitor_seen: BTreeSet<String>,
    detection_times: HashMap<String, Instant>,
    copy_jobs: HashSet<String>,
    pub slots: Vec<Slot>,
}

/// Innere Datenstruktur des Monitors.
impl Inner {
    pub fn is_copying(&self) -> bool {
        !self.copy_jobs.is_empty()
    }

    /// Automatische Wiedergabe nur unterdrücken, solange die Überwachung läuft und die Option aktiv ist.
    pub fn sync_autoplay(&self) {
        crate::autoplay::set_suppressed(self.running && !self.running_stop && self.settings.suppress_autoplay);
    }
}

pub struct Core {
    pub app: AppHandle,
    pub settings_file: PathBuf,
    inner: Mutex<Inner>,
}

pub type Shared = Arc<Core>;

impl Core {
    pub fn new(app: AppHandle, settings_file: PathBuf, settings: Settings) -> Self {
        let slots = (0..MAX_STICKS)
            .map(|_| Slot { drive: String::new(), status: "grau" })
            .collect();
        Self {
            app,
            settings_file,
            inner: Mutex::new(Inner {
                settings,
                running: false,
                running_stop: false,
                source: String::new(),
                already_seen: HashSet::new(),
                monitor_seen: BTreeSet::new(),
                detection_times: HashMap::new(),
                copy_jobs: HashSet::new(),
                slots,
            }),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ---------- Kommunikation mit der Oberfläche ----------

    pub fn log(&self, message: impl AsRef<str>) {
        let ts = Local::now().format("%H:%M:%S");
        let _ = self.app.emit("log", format!("[{ts}] {}", message.as_ref()));
    }

    fn push_slots(&self, inner: &Inner) {
        let _ = self.app.emit("slots", &inner.slots);
    }

    fn push_status(&self, inner: &Inner) {
        let running = inner.running && !inner.running_stop;
        let _ = self.app.emit("status", serde_json::json!({ "running": running }));
    }

    // Meldungsfenster über dem Hauptfenster (blockiert nicht).
    pub fn show_message(&self, kind: MessageDialogKind, title: &str, message: impl Into<String>) {
        let mut dialog = self.app.dialog().message(message).title(title).kind(kind);
        if let Some(win) = self.app.get_webview_window("main") {
            dialog = dialog.parent(&win);
        }
        dialog.show(|_| {});
    }

    // ---------- Stick-Plätze ----------

    fn set_stick_label(&self, inner: &mut Inner, drive: &str) {
        if inner.slots.iter().any(|s| s.drive == drive) {
            return;
        }
        if let Some(free) = inner.slots.iter_mut().find(|s| s.drive.is_empty()) {
            free.drive = drive.to_string();
        }
        self.push_slots(inner);
    }

    // drive = None betrifft alle Plätze
    fn delete_stick_label(&self, inner: &mut Inner, drive: Option<&str>) {
        for s in inner.slots.iter_mut() {
            match drive {
                None => s.drive.clear(),
                Some(d) if s.drive == d => {
                    s.drive.clear();
                    break;
                }
                _ => {}
            }
        }
        self.push_slots(inner);
    }

    fn set_stick_image(&self, inner: &mut Inner, drive: Option<&str>, status: &'static str) {
        for s in inner.slots.iter_mut() {
            match drive {
                None => s.status = status,
                Some(d) if s.drive == d => {
                    s.status = status;
                    break;
                }
                _ => {}
            }
        }
        self.push_slots(inner);
    }
}

// ---------- Kopieren ----------

// Kopiert den Ordnerinhalt (nicht den Ordner selbst) und überschreibt vorhandene Dateien.
// Verknüpfungen im Ziel werden nicht verfolgt, damit nichts außerhalb des Sticks beschrieben wird.
fn copy_dir_contents(source: &Path, target: &Path) -> io::Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let to = target.join(entry.file_name());
        if is_link(&to) {
            return Err(io::Error::other(format!(
                "{} ist eine Verknüpfung und wird aus Sicherheitsgründen nicht beschrieben.",
                to.display()
            )));
        }
        if entry.file_type()?.is_dir() {
            copy_dir_contents(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), &to)?;
            flush_to_disk(&to)?;
        }
    }
    Ok(())
}

// Schreibt die Datei vollständig auf den Datenträger (FlushFileBuffers), statt sie im
// Windows-Schreibcache zu lassen. Erst danach gilt sie als kopiert.
// Schreibgeschützte Dateien werden dafür kurz beschreibbar gemacht und danach wieder geschützt.
// (Die Clippy-Warnung betrifft Unix-Rechte; unter Windows entfernt dies nur das Schreibschutz-Attribut.)
#[allow(clippy::permissions_set_readonly_false)]
fn flush_to_disk(path: &Path) -> io::Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    let readonly = permissions.readonly();
    if readonly {
        permissions.set_readonly(false);
        fs::set_permissions(path, permissions.clone())?;
    }
    let result = fs::OpenOptions::new().write(true).open(path).and_then(|f| f.sync_all());
    if readonly {
        permissions.set_readonly(true);
        fs::set_permissions(path, permissions)?;
    }
    result
}

// Löscht das in den Einstellungen angegebene Verzeichnis auf dem Stick.
// Nur Pfade innerhalb des Sticks sind erlaubt, das Stammverzeichnis selbst nie.
fn delete_folder_on_drive(core: &Core, settings: &Settings, drive: &str) -> Result<(), String> {
    if !settings.delete_enabled {
        return Ok(());
    }
    let target = resolve_stick_folder(drive, &settings.delete_folder)?;
    if !target.exists() {
        core.log(format!(
            "Löschverzeichnis {} nicht vorhanden, nichts zu löschen.",
            target.display()
        ));
        return Ok(());
    }
    core.log(format!("Lösche {}", target.display()));
    fs::remove_dir_all(&target).map_err(|e| e.to_string())
}

fn copy_drive_steps(core: &Core, drive: &str) -> Result<(), String> {
    if !Path::new(drive).exists() {
        core.log(format!("Kopierfehler: Stick {drive} nicht mehr vorhanden."));
        return Ok(());
    }
    // Kurze Pause, um sicherzustellen, dass der Stick erkannt wurde
    core.lock().already_seen.insert(drive.to_string());
    thread::sleep(Duration::from_secs(2));
    let (source, settings) = {
        let mut inner = core.lock();
        core.set_stick_image(&mut inner, Some(drive), "gelb");
        (inner.source.clone(), inner.settings.clone())
    };

    // Unmittelbar vor dem Kopieren: Quelle und Stick müssen lokale Laufwerke sein
    let source = assert_local_path(&source, "Quellordner")?;
    assert_local_path(drive, "USB-Stick")?;

    delete_folder_on_drive(core, &settings, drive)?;
    // Ohne aktivierten Zielordner wird direkt ins Stammverzeichnis des Sticks kopiert
    let target = if settings.target_enabled {
        resolve_stick_folder(drive, &settings.target_folder)?
    } else {
        PathBuf::from(drive)
    };
    core.log(format!("Kopiere Dateien von {source} nach {}", target.display()));

    copy_dir_contents(Path::new(&source), &target).map_err(|e| e.to_string())?;

    // Kurze Pause nach dem Kopieren, bevor "Fertig" angezeigt wird
    thread::sleep(Duration::from_secs(3));

    core.set_stick_image(&mut core.lock(), Some(drive), "gruen");
    core.log(format!("Kopiervorgang von {drive} abgeschlossen."));

    if settings.open_explorer {
        let _ = Command::new("explorer.exe").arg(drive).spawn();
    }
    Ok(())
}

fn copy_drive(core: Shared, drive: String) {
    if let Err(err) = copy_drive_steps(&core, &drive) {
        core.log(format!(
            "Kopierfehler: Stick {drive} konnte nicht beschrieben werden. ({err})"
        ));
        core.set_stick_image(&mut core.lock(), Some(&drive), "rot");
    }
    core.lock().copy_jobs.remove(&drive);
}

// ---------- Überwachung (entspricht usb_monitor, ein Durchlauf je Laufwerksmeldung) ----------

pub fn monitor_tick(core: &Shared, drives: Vec<String>) {
    let mut guard = core.lock();
    let inner = &mut *guard;
    if !inner.running {
        return;
    }
    let current: BTreeSet<String> = drives.into_iter().collect();
    let now = Instant::now();

    for drive in &current {
        // Neuer Stick und max. 6 Sticks überwachen
        if !inner.monitor_seen.contains(drive) && inner.monitor_seen.len() < MAX_STICKS {
            if !inner.running_stop {
                core.set_stick_label(inner, drive);
                core.log(format!("USB-Stick erkannt: {drive}"));
            }
            inner.monitor_seen.insert(drive.clone());
            inner.detection_times.insert(drive.clone(), now);
        }

        // 1 Sekunde nach Erkennung kopieren
        let due = inner
            .detection_times
            .get(drive)
            .is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(1));
        if !inner.running_stop
            && due
            && !inner.copy_jobs.contains(drive)
            && !inner.already_seen.contains(drive)
        {
            inner.copy_jobs.insert(drive.clone());
            let (core, drive) = (core.clone(), drive.clone());
            thread::spawn(move || copy_drive(core, drive));
        }
    }

    // Entfernte Sticks
    let removed: Vec<String> = inner.monitor_seen.difference(&current).cloned().collect();
    for drive in removed {
        core.log(format!("USB-Stick entfernt: {drive}"));
        inner.monitor_seen.remove(&drive);
        inner.already_seen.remove(&drive);
        inner.detection_times.remove(&drive);
        core.set_stick_image(inner, Some(&drive), "grau");
        core.delete_stick_label(inner, Some(&drive));
    }

    // Gestoppt und keine Sticks mehr gesteckt -> zurücksetzen
    if inner.running_stop && current.is_empty() {
        inner.running = false;
        inner.already_seen.clear();
        inner.monitor_seen.clear();
        core.set_stick_image(inner, None, "grau");
        core.delete_stick_label(inner, None);
    }
}

pub fn start_monitoring(core: &Core) {
    let mut inner = core.lock();
    inner.source = inner.settings.selected_folder();
    let source = inner.source.clone();
    if !source.is_empty() {
        if let Some(error) = check_local_path_syntax(&source) {
            core.show_message(
                MessageDialogKind::Error,
                "Fehler",
                format!("Quellordner ist nicht lokal:\n\n{error}"),
            );
            return;
        }
    }
    if source.is_empty() || !Path::new(&source).exists() {
        core.show_message(MessageDialogKind::Error, "Fehler", "Quellordner existiert nicht.");
        return;
    }
    let s = &inner.settings;
    let checks = [
        (s.target_enabled, &s.target_folder, "Ungültiger Zielordner"),
        (s.delete_enabled, &s.delete_folder, "Ungültiges Löschverzeichnis"),
    ];
    for (enabled, folder, title) in checks {
        if !enabled {
            continue;
        }
        if let Some(error) = validate_stick_folder(folder) {
            core.show_message(MessageDialogKind::Error, "Fehler", format!("{title}:\n\n{error}"));
            return;
        }
    }
    inner.running_stop = false;
    inner.running = true;
    inner.sync_autoplay();
    core.push_status(&inner);
    core.log("USB-Überwachung gestartet.");
}

pub fn stop_monitoring(core: &Core) {
    let mut inner = core.lock();
    if !inner.running {
        return;
    }
    inner.running_stop = true;
    inner.sync_autoplay();
    core.push_status(&inner);
    core.log("USB-Überwachung gestoppt.");
    inner.already_seen.clear();
    inner.monitor_seen.clear();
    inner.detection_times.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    // Kopiert einen Ordner mit Unterordner und schreibgeschützter Datei und schreibt alles durch.
    #[test]
    #[allow(clippy::permissions_set_readonly_false)]
    fn copy_flushes_files_and_keeps_readonly() {
        let base = std::env::temp_dir().join(format!("portpilot-copy-{}", std::process::id()));
        let (src, dst) = (base.join("src"), base.join("dst"));
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("a.txt"), "Hallo").unwrap();
        fs::write(src.join("sub").join("b.txt"), "Welt").unwrap();
        let ro = src.join("ro.txt");
        fs::write(&ro, "geschützt").unwrap();
        let mut p = fs::metadata(&ro).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&ro, p).unwrap();

        copy_dir_contents(&src, &dst).unwrap();

        assert_eq!(fs::read_to_string(dst.join("a.txt")).unwrap(), "Hallo");
        assert_eq!(fs::read_to_string(dst.join("sub").join("b.txt")).unwrap(), "Welt");
        assert!(fs::metadata(dst.join("ro.txt")).unwrap().permissions().readonly());

        for f in [&ro, &dst.join("ro.txt")] {
            let mut p = fs::metadata(f).unwrap().permissions();
            p.set_readonly(false);
            fs::set_permissions(f, p).unwrap();
        }
        fs::remove_dir_all(&base).unwrap();
    }
}
