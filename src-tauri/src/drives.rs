// Erkennt Wechseldatenträger (Ersatz für psutil.disk_partitions + "removable").
// Fragt jede Sekunde über die Win32-API (GetLogicalDrives/GetDriveTypeW) die
// eingesteckten Wechseldatenträger ab und meldet sie als Liste, z. B. ["E:\", "F:\"].
use std::{ptr, thread, time::Duration};
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::Diagnostics::Debug::{
    SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX,
};

const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOTE: u32 = 4;
const INTERVAL: Duration = Duration::from_millis(1000);

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

// Laufwerkstyp eines Stammverzeichnisses wie "E:\".
pub fn drive_type(root: &str) -> u32 {
    unsafe { GetDriveTypeW(wide(root).as_ptr()) }
}

// Erlaubte Laufwerkstypen: lokale Laufwerke, Wechseldatenträger und Netzlaufwerke.
pub fn is_allowed_type(drive_type: u32) -> bool {
    matches!(drive_type, DRIVE_REMOVABLE | DRIVE_FIXED | DRIVE_REMOTE)
}

pub fn drive_type_name(drive_type: u32) -> &'static str {
    match drive_type {
        1 => "NoRootDirectory",
        DRIVE_REMOVABLE => "Removable",
        DRIVE_FIXED => "Fixed",
        DRIVE_REMOTE => "Network",
        5 => "CDRom",
        6 => "Ram",
        _ => "Unknown",
    }
}

// Ein Laufwerk gilt als bereit, wenn ein Datenträger eingelegt ist
// (Kartenleser ohne Karte melden sich zwar als Wechseldatenträger, sind aber nicht bereit).
fn is_ready(root: &str) -> bool {
    let w = wide(root);
    unsafe { GetDiskFreeSpaceExW(w.as_ptr(), ptr::null_mut(), ptr::null_mut(), ptr::null_mut()) != 0 }
}

// Scannt alle Wechseldatenträger und gibt die bereiten zurück.
pub fn scan() -> Vec<String> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", (b'A' + i) as char))
        .filter(|root| drive_type(root) == DRIVE_REMOVABLE && is_ready(root))
        .collect()
}

// Verhindert Windows-Meldungen wie „Kein Datenträger“ bei leeren Kartenlesern.
pub fn suppress_error_dialogs() {
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX);
    }
}

// Überwacht die Wechseldatenträger in einem eigenen Thread und meldet jede Sekunde die aktuelle Liste.
pub fn watch(on_drives: impl Fn(Vec<String>) + Send + 'static) {
    thread::spawn(move || loop {
        on_drives(scan());
        thread::sleep(INTERVAL);
    });
}
