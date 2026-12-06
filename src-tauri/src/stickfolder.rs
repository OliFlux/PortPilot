// Prüfung von Ordnerangaben auf dem Stick (Zielordner, Löschverzeichnis).
// Erlaubt sind nur Unterverzeichnisse relativ zum Stick, niemals ein ganzer Datenträger.
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

// Nur diese Zeichen sind erlaubt: Buchstaben (auch Umlaute), Ziffern, Leerzeichen, - _ . und \ /
static ALLOWED_CHARS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\p{L}\p{N} _\-.\\/]+$").unwrap());
static DOTS_ONLY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[. ]+$").unwrap());

fn parts(folder: &str) -> impl Iterator<Item = &str> {
    folder.split(['\\', '/']).filter(|p| !p.is_empty())
}

// Liefert eine Fehlermeldung oder None, wenn die Eingabe gültig ist.
pub fn validate_stick_folder(value: &str) -> Option<String> {
    let folder = value.trim();
    let error = if folder.is_empty() {
        "Bitte ein Verzeichnis angeben."
    } else if folder.contains(':') {
        "Laufwerksangaben wie „C:“ oder „:“ sind nicht erlaubt."
    } else if folder.starts_with(['\\', '/']) {
        "Pfad muss relativ zum Stick sein (ohne führendes „\\“ oder „/“)."
    } else if !ALLOWED_CHARS.is_match(folder) {
        "Ungültige Zeichen. Erlaubt sind Buchstaben, Ziffern, Leerzeichen, - _ . und \\ als Trenner."
    } else if parts(folder).next().is_none() {
        "Bitte ein Verzeichnis angeben."
    } else if parts(folder).any(|p| DOTS_ONLY.is_match(p)) {
        "„.“ und „..“ sind im Pfad nicht erlaubt."
    } else {
        return None;
    };
    Some(error.into())
}

// Liefert den absoluten Pfad auf dem Stick. Fehler, wenn der Pfad ungültig ist,
// nicht echt unterhalb des Stick-Stammverzeichnisses liegt oder über eine Verknüpfung führt.
pub fn resolve_stick_folder(drive: &str, value: &str) -> Result<PathBuf, String> {
    if let Some(error) = validate_stick_folder(value) {
        return Err(error);
    }
    let root = PathBuf::from(drive);
    let mut target = root.clone();
    for part in parts(value.trim()) {
        target.push(part);
    }
    if target == root || !target.starts_with(&root) {
        return Err(format!("Ungültiger Pfad auf dem Stick: {value}"));
    }
    ensure_no_links(drive, &target)?;
    Ok(target)
}

// Windows-Attribut für Verknüpfungen (symbolische Links, Junctions, Bereitstellungspunkte)
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

// true, wenn der Pfad selbst eine Verknüpfung ist. Nicht vorhandene Pfade sind keine.
pub fn is_link(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
        .unwrap_or(false)
}

// Stellt sicher, dass kein Teil des Pfades unterhalb des Stick-Stammverzeichnisses
// eine Verknüpfung ist. Sonst könnte z. B. X:\Daten auf C:\Users zeigen und
// Löschen oder Kopieren würde außerhalb des Sticks stattfinden.
pub fn ensure_no_links(drive: &str, target: &Path) -> Result<(), String> {
    let root = PathBuf::from(drive);
    let relative = target
        .strip_prefix(&root)
        .map_err(|_| format!("Ungültiger Pfad auf dem Stick: {}", target.display()))?;
    let mut current = root;
    for part in relative.components() {
        current.push(part);
        if is_link(&current) {
            return Err(format!(
                "{} ist eine Verknüpfung und wird aus Sicherheitsgründen nicht verwendet.",
                current.display()
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    // Simuliert einen Stick mit einer Junction, die nach außen zeigt.
    #[test]
    fn junction_on_stick_is_rejected() {
        let base = std::env::temp_dir().join(format!("portpilot-test-{}", std::process::id()));
        let stick = base.join("stick");
        let outside = base.join("outside");
        fs::create_dir_all(stick.join("normal")).unwrap();
        fs::create_dir_all(outside.join("sub")).unwrap();
        let link = stick.join("Daten");
        let ok = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .status()
            .unwrap()
            .success();
        assert!(ok, "Junction konnte nicht angelegt werden");

        let drive = format!("{}\\", stick.display());
        assert!(is_link(&link));
        assert!(!is_link(&stick.join("normal")));
        assert!(resolve_stick_folder(&drive, r"Daten\sub").is_err());
        assert!(resolve_stick_folder(&drive, "Daten").is_err());
        assert!(resolve_stick_folder(&drive, r"normal\neu").is_ok());

        fs::remove_dir(&link).unwrap(); // entfernt nur die Junction
        assert!(outside.join("sub").exists());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn invalid_folders_are_rejected() {
        for bad in ["", r"C:\x", r"\x", "..", r"a\..\b", "a*b"] {
            assert!(validate_stick_folder(bad).is_some(), "{bad}");
        }
        assert!(validate_stick_folder(r"Ordner\Unterordner").is_none());
    }
}
