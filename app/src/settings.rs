#![allow(dead_code)] // persisted again when the Settings page is rebuilt

use std::path::Path;

use crate::i18n::Lang;

/// App settings kept in `settings.json` next to the database. There is no
/// settings table in the store; this file is the shell's own record.
#[derive(Clone, Copy)]
pub struct Settings {
    pub dark: bool,
    pub lang: Lang,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: false,
            lang: Lang::En,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            return Self::default();
        };
        Self {
            dark: value.get("dark").and_then(|d| d.as_bool()).unwrap_or(false),
            lang: value
                .get("lang")
                .and_then(|l| l.as_str())
                .and_then(Lang::from_code)
                .unwrap_or_default(),
        }
    }

    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let text = format!(
            "{{\n  \"dark\": {},\n  \"lang\": \"{}\"\n}}\n",
            self.dark,
            self.lang.code()
        );
        let _ = std::fs::write(path, text);
    }
}
