// Windows-Funktionen, die schon vor dem Start von Tauri gebraucht werden:
// nur eine Instanz zulassen und einfache Meldungsfenster.
use crate::drives::wide;
use std::ptr;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, MessageBoxW, SetForegroundWindow, ShowWindow, IDYES, MB_ICONERROR,
    MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO, SW_RESTORE,
};

// Liefert false, wenn das Programm bereits läuft. Der Mutex bleibt bis zum Programmende bestehen.
pub fn acquire_single_instance() -> bool {
    let name = wide("Local\\de.erdelt.portpilot");
    unsafe {
        CreateMutexW(ptr::null(), 0, name.as_ptr());
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

// Holt das Fenster der bereits laufenden Instanz nach vorne.
pub fn focus_existing_window(title: &str) {
    let title = wide(title);
    unsafe {
        let hwnd = FindWindowW(ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            return;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
}

fn message_box(title: &str, text: &str, style: u32) -> i32 {
    let (title, text) = (wide(title), wide(text));
    unsafe { MessageBoxW(ptr::null_mut(), text.as_ptr(), title.as_ptr(), style | MB_SETFOREGROUND) }
}

pub fn show_error(title: &str, text: &str) {
    message_box(title, text, MB_ICONERROR);
}

// Ja/Nein-Abfrage mit Warnsymbol. Liefert true bei „Ja“.
pub fn ask_yes_no(title: &str, text: &str) -> bool {
    message_box(title, text, MB_YESNO | MB_ICONWARNING) == IDYES
}
