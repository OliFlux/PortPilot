// Liest/schreibt die Einstellungen als settings.json.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{fs, io, path::Path};

/// Eine Quelle: frei wählbare Bezeichnung und Ordner
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Source {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub folder: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Settings {
    pub sources: Vec<Source>,
    pub selected_source: usize,
    pub target_folder: String,
    pub target_enabled: bool,
    pub delete_folder: String,
    pub delete_enabled: bool,
    pub open_explorer: bool,
    pub suppress_autoplay: bool,
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sources: vec![
                Source { label: "Deutsch".into(), folder: String::new() },
                Source { label: "Englisch".into(), folder: String::new() },
            ],
            selected_source: 0,
            target_folder: String::new(),
            target_enabled: false,
            delete_folder: String::new(),
            delete_enabled: false,
            open_explorer: false,
            suppress_autoplay: true,
            theme: "system".into(),
        }
    }
}

// Ja/Nein-Werte: true, "1", 1 und "true" gelten als ja.
fn to_bool(value: &Value) -> bool {
    match value {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() == Some(1.0),
        Value::String(s) => s == "1" || s == "true",
        _ => false,
    }
}

fn to_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

impl Settings {
    // Übernimmt einen Wert und bringt ihn auf den passenden Typ. Unbekannte Schlüssel werden ignoriert.
    pub fn set(&mut self, key: &str, value: &Value) {
        match key {
            "sources" => {
                if let Ok(sources) = serde_json::from_value::<Vec<Source>>(value.clone()) {
                    if !sources.is_empty() {
                        self.sources = sources;
                    }
                }
                self.clamp_selection();
            }
            "selected-source" => {
                self.selected_source = value.as_u64().unwrap_or(0) as usize;
                self.clamp_selection();
            }
            // Ältere settings.json: feste Ordner für Deutsch/Englisch
            "german-folder" => self.legacy_folder(0, "Deutsch", value),
            "english-folder" => self.legacy_folder(1, "Englisch", value),
            "target-folder" => self.target_folder = to_text(value),
            "target-enabled" => self.target_enabled = to_bool(value),
            "delete-folder" => self.delete_folder = to_text(value),
            "delete-enabled" => self.delete_enabled = to_bool(value),
            "open-explorer" => self.open_explorer = to_bool(value),
            "suppress-autoplay" => self.suppress_autoplay = to_bool(value),
            "theme" => self.theme = to_text(value),
            _ => {}
        }
    }

    pub fn apply(&mut self, values: &Map<String, Value>) {
        for (key, value) in values {
            self.set(key, value);
        }
    }

    /// Ordner der ausgewählten Quelle
    pub fn selected_folder(&self) -> String {
        self.sources
            .get(self.selected_source)
            .map(|s| s.folder.clone())
            .unwrap_or_default()
    }

    fn clamp_selection(&mut self) {
        if self.selected_source >= self.sources.len() {
            self.selected_source = self.sources.len().saturating_sub(1);
        }
    }

    fn legacy_folder(&mut self, index: usize, label: &str, value: &Value) {
        while self.sources.len() <= index {
            self.sources.push(Source::default());
        }
        self.sources[index] = Source { label: label.into(), folder: to_text(value) };
    }
}

pub fn load(file: &Path) -> Settings {
    let mut settings = Settings::default();
    match fs::read_to_string(file) {
        Ok(text) => match serde_json::from_str::<Map<String, Value>>(text.trim_start_matches('\u{feff}')) {
            Ok(values) => settings.apply(&values),
            Err(err) => eprintln!("settings.json nicht lesbar: {err}"),
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => eprintln!("settings.json nicht lesbar: {err}"),
    }
    settings
}

pub fn save(file: &Path, settings: &Settings) -> io::Result<()> {
    let mut text = serde_json::to_string_pretty(settings)?;
    text.push('\n');
    fs::write(file, text)
}
