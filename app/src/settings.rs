#![allow(dead_code)] // persisted again when the Settings page is rebuilt

use std::path::Path;

use gpui_kit::WindowAppearance;

use crate::i18n::Lang;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppMode {
    #[default]
    Console,
    Studio,
}

/// Persisted theme choice. `System` follows the window's appearance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    Light,
    Dark,
    #[default]
    System,
}

impl ThemeChoice {
    pub fn code(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            "system" => Some(Self::System),
            _ => None,
        }
    }

    /// Whether this choice paints the dark palette in `appearance`.
    pub fn is_dark(self, appearance: WindowAppearance) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::System => matches!(
                appearance,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        }
    }
}

/// App settings kept in `settings.json` next to the database. There is no
/// settings table in the store; this file is the shell's own record.
#[derive(Clone, Copy)]
pub struct Settings {
    pub mode: AppMode,
    pub theme: ThemeChoice,
    pub lang: Lang,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: AppMode::default(),
            theme: ThemeChoice::Dark,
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
        let theme = value
            .get("theme")
            .and_then(|theme| theme.as_str())
            .and_then(ThemeChoice::from_code)
            // Older builds persisted only the resolved light/dark state.
            .or_else(|| {
                value
                    .get("dark")
                    .and_then(|dark| dark.as_bool())
                    .map(|dark| {
                        if dark {
                            ThemeChoice::Dark
                        } else {
                            ThemeChoice::Light
                        }
                    })
            })
            .unwrap_or_default();
        Self {
            mode: match value.get("mode").and_then(|m| m.as_str()) {
                Some("studio") => AppMode::Studio,
                _ => AppMode::Console,
            },
            theme,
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
            "{{\n  \"mode\": \"{}\",\n  \"theme\": \"{}\",\n  \"lang\": \"{}\"\n}}\n",
            match self.mode {
                AppMode::Console => "console",
                AppMode::Studio => "studio",
            },
            self.theme.code(),
            self.lang.code()
        );
        let _ = std::fs::write(path, text);
    }
}
