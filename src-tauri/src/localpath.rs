// Prüft, ob ein Pfad ein Laufwerks- oder Netzwerkpfad ist (keine Internet-Adresse).
// Erlaubt:       C:\Ordner, \\server\freigabe\Ordner, verbundene Netzlaufwerke (Z:)
// Nicht erlaubt: ftp://, http://, www., WebDAV-Pfade über das Internet (\\www.x.de\..., \\server@SSL\...)
use crate::drives;
use regex::Regex;
use std::{fs, path::Path, sync::LazyLock};

static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[a-z][a-z0-9+.-]*://").unwrap());
static WWW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^www\.").unwrap());
static DRIVE_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[a-z]:[\\/]").unwrap());
static DAV_ROOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^davwwwroot$").unwrap());
// \\server\freigabe[\...] - Servername ohne Sonderzeichen, keine Gerätepfade wie \\?\ oder \\.\
static UNC_PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^\\\\([^\\/?*:<>"|]+)\\([^\\/?*:<>"|]+)(\\|$)"#).unwrap());

// Reine Prüfung der Schreibweise. Liefert eine Fehlermeldung oder None.
pub fn check_local_path_syntax(value: &str) -> Option<String> {
    let p = value.trim();
    // Leere Eingabe prüfen
    if p.is_empty() {
        return Some("Kein Pfad angegeben.".into());
    }
    // Internet-Adressen prüfen
    if SCHEME.is_match(p) {
        return Some(format!("Internet-/FTP-Adressen sind nicht erlaubt: {p}"));
    }
    // WWW-Präfix prüfen
    if WWW.is_match(p) {
        return Some(format!("Internet-Adressen sind nicht erlaubt: {p}"));
    }
    // Laufwerksbuchstaben prüfen
    if DRIVE_PATH.is_match(p) {
        return None;
    }
    // UNC-Pfade prüfen
    let Some(unc) = UNC_PATH.captures(p) else {
        return Some(format!("Kein gültiger Pfad (z. B. C:\\Ordner oder \\\\server\\freigabe): {p}"));
    };
    // Servername prüfen
    let server = &unc[1];
    if server == "." || server == "?" {
        return Some(format!("Gerätepfade sind nicht erlaubt: {p}"));
    }
    // Internet-Adressen (WebDAV) prüfen
    if WWW.is_match(server) || server.contains('@') || DAV_ROOT.is_match(&unc[2]) {
        return Some(format!("Internet-Adressen (WebDAV) sind nicht erlaubt: {p}"));
    }
    None
}

// Wandelt \\?\C:\... und \\?\UNC\server\... wieder in normale Pfade um.
fn strip_verbatim(path: &Path) -> String {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s.into_owned()
    }
}

// Vollständige Prüfung direkt vor dem Kopieren. Fehler, wenn der Pfad nicht erlaubt ist.
pub fn assert_local_path(value: &str, label: &str) -> Result<String, String> {
    if let Some(error) = check_local_path_syntax(value) {
        return Err(format!("{label}: {error}"));
    }

    // Tatsächlichen Pfad ermitteln (löst Verknüpfungen und verbundene Netzlaufwerke auf)
    let p = value.trim();
    let real = fs::canonicalize(p).map_err(|err| format!("{label}: {p} nicht erreichbar ({err})"))?;
    let real = strip_verbatim(&real);
    if check_local_path_syntax(&real).is_some() {
        return Err(format!("{label}: verweist auf eine nicht erlaubte Adresse ({real})"));
    }

    // Netzwerkpfade haben keinen Laufwerksbuchstaben, dort ist die Prüfung hier fertig
    if real.starts_with(r"\\") {
        return Ok(real);
    }

    let letter = real[..1].to_uppercase();
    let drive_type = drives::drive_type(&format!("{letter}:\\"));
    if !drives::is_allowed_type(drive_type) {
        return Err(format!(
            "{label}: Laufwerk {letter}: ist nicht erlaubt ({})",
            drives::drive_type_name(drive_type)
        ));
    }
    Ok(real)
}
