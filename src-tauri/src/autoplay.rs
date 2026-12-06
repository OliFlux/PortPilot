// Unterdrückt die automatische Wiedergabe von Windows (Explorer-Fenster, Auswahldialog),
// solange PortPilot Sticks überwacht. Die Windows-Einstellung selbst wird nicht verändert.
//
// Dazu wird ein IQueryCancelAutoPlay-Objekt in der Running Object Table angemeldet. Windows fragt
// es bei jedem eingesteckten Datenträger und bricht die automatische Wiedergabe ab, wenn es
// S_FALSE liefert. Endet PortPilot (auch durch Absturz), verschwindet die Anmeldung von selbst.
use std::sync::mpsc::{channel, Sender};
use std::sync::{LazyLock, Mutex};
use std::thread;
use windows::core::{implement, Error, Result, PCWSTR};
use windows::Win32::Foundation::S_FALSE;
use windows::Win32::System::Com::{
    CoInitializeEx, CreateClassMoniker, GetRunningObjectTable, COINIT_MULTITHREADED,
    ROTFLAGS_REGISTRATIONKEEPSALIVE,
};
use windows::Win32::UI::Shell::{IQueryCancelAutoPlay, IQueryCancelAutoPlay_Impl, QueryCancelAutoPlay};

#[implement(IQueryCancelAutoPlay)]
struct CancelAutoPlay;

impl IQueryCancelAutoPlay_Impl for CancelAutoPlay_Impl {
    // S_FALSE = automatische Wiedergabe abbrechen
    fn AllowAutoPlay(&self, _path: &PCWSTR, _content: u32, _label: &PCWSTR, _serial: u32) -> Result<()> {
        Err(Error::from_hresult(S_FALSE))
    }
}

// Die Anmeldung läuft in einem eigenen Thread, der COM initialisiert lässt.
static WORKER: LazyLock<Mutex<Sender<bool>>> = LazyLock::new(|| {
    let (tx, rx) = channel::<bool>();
    thread::spawn(move || {
        if let Err(err) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok() {
            eprintln!("Automatische Wiedergabe: COM nicht verfügbar ({err})");
            return;
        }
        let mut cookie: Option<u32> = None;
        for active in rx {
            match (active, cookie) {
                (true, None) => match register() {
                    Ok(c) => cookie = Some(c),
                    Err(err) => eprintln!("Automatische Wiedergabe nicht unterdrückbar: {err}"),
                },
                (false, Some(c)) => {
                    if let Ok(rot) = unsafe { GetRunningObjectTable(0) } {
                        let _ = unsafe { rot.Revoke(c) };
                    }
                    cookie = None;
                }
                _ => {}
            }
        }
    });
    Mutex::new(tx)
});

fn register() -> Result<u32> {
    unsafe {
        let rot = GetRunningObjectTable(0)?;
        let moniker = CreateClassMoniker(&QueryCancelAutoPlay)?;
        let object: IQueryCancelAutoPlay = CancelAutoPlay.into();
        rot.Register(ROTFLAGS_REGISTRATIONKEEPSALIVE, &object, &moniker)
    }
}

/// true: automatische Wiedergabe unterdrücken, false: Windows-Verhalten wiederherstellen.
pub fn set_suppressed(active: bool) {
    if let Ok(tx) = WORKER.lock() {
        let _ = tx.send(active);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use windows::core::Interface;

    // Fragt die Running Object Table so ab, wie es Windows beim Einstecken eines Sticks tut.
    fn query() -> Option<windows::core::HRESULT> {
        unsafe {
            let rot = GetRunningObjectTable(0).ok()?;
            let moniker = CreateClassMoniker(&QueryCancelAutoPlay).ok()?;
            let obj = rot.GetObject(&moniker).ok()?;
            let qcap: IQueryCancelAutoPlay = obj.cast().ok()?;
            // Direkt über die Vtable, da die Komfortfunktion S_FALSE als Erfolg (Ok) meldet
            let label = windows::core::w!("Stick");
            let path = windows::core::w!("E:\\");
            Some((qcap.vtable().AllowAutoPlay)(qcap.as_raw(), path, 0, label, 0))
        }
    }

    #[test]
    fn registers_and_cancels_autoplay() {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok().unwrap();
        set_suppressed(true);
        thread::sleep(Duration::from_millis(300));
        assert_eq!(query(), Some(S_FALSE));
        set_suppressed(false);
        thread::sleep(Duration::from_millis(300));
        assert_eq!(query(), None);
    }
}
