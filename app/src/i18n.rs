#![allow(dead_code)] // formatting helpers serve the pages being rebuilt gradually

use std::collections::HashMap;
use std::sync::LazyLock;

use kemxtri_host::error::{CommandError, MessageDto, ParamDto};

use crate::i18n_catalog::{EN, ID};

/// UI language. The shell currently locks this to English (no language
/// option in Settings yet); the Indonesian catalog is kept dormant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Id,
}

impl Lang {
    pub fn code(&self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Id => "id",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Lang::En),
            "id" => Some(Lang::Id),
            _ => None,
        }
    }

    fn catalog(&self) -> &'static HashMap<&'static str, (&'static str, &'static str)> {
        static EN_MAP: LazyLock<HashMap<&'static str, (&'static str, &'static str)>> =
            LazyLock::new(|| {
                EN.iter()
                    .map(|(k, one, other)| (*k, (*one, *other)))
                    .collect()
            });
        static ID_MAP: LazyLock<HashMap<&'static str, (&'static str, &'static str)>> =
            LazyLock::new(|| {
                ID.iter()
                    .map(|(k, one, other)| (*k, (*one, *other)))
                    .collect()
            });
        match self {
            Lang::En => &EN_MAP,
            Lang::Id => &ID_MAP,
        }
    }
}

/// One `{slot}` value: text as-is, or a number with thousands separators.
pub enum P<'a> {
    S(&'a str),
    N(f64),
}

enum ParamOwned {
    Text(String),
    Number(f64),
}

fn translate_inner(lang: Lang, key: &str, params: &[(&str, ParamOwned)]) -> String {
    let Some((one, other)) = lang.catalog().get(key) else {
        return key.to_owned();
    };
    let count = params
        .iter()
        .find_map(|(name, value)| match (*name, value) {
            ("count", ParamOwned::Number(n)) => Some(*n),
            _ => None,
        });
    let raw = if other.is_empty() || (lang == Lang::En && count == Some(1.0)) {
        *one
    } else {
        *other
    };

    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(open) = rest.find('{') {
        let Some(close_rel) = rest[open + 1..].find('}') else {
            break;
        };
        let name = &rest[open + 1..open + 1 + close_rel];
        out.push_str(&rest[..open]);
        match params.iter().find(|(n, _)| *n == name) {
            Some((_, ParamOwned::Text(s))) => out.push_str(s),
            Some((_, ParamOwned::Number(n))) => out.push_str(&count_format(lang, *n)),
            None => {
                out.push('{');
                out.push_str(name);
                out.push('}');
            }
        }
        rest = &rest[open + 1 + close_rel + 1..];
    }
    out.push_str(rest);
    out
}

/// Translates `key` with `{slot}` params. A missing key renders as itself.
pub fn translate(lang: Lang, key: &str, params: &[(&str, P<'_>)]) -> String {
    let owned: Vec<(&str, ParamOwned)> = params
        .iter()
        .map(|(name, value)| {
            (
                *name,
                match value {
                    P::S(s) => ParamOwned::Text((*s).to_owned()),
                    P::N(n) => ParamOwned::Number(*n),
                },
            )
        })
        .collect();
    translate_inner(lang, key, &owned)
}

/// Translates a backend message (key + slots) for display.
pub fn translate_message(message: &MessageDto, lang: Lang) -> String {
    let params: Vec<(&str, ParamOwned)> = message
        .params
        .iter()
        .map(|(name, value)| {
            (
                name.as_str(),
                match value {
                    ParamDto::Text(s) => ParamOwned::Text(s.clone()),
                    ParamDto::Number(n) => ParamOwned::Number(*n),
                    ParamDto::Message(inner) => ParamOwned::Text(translate_message(inner, lang)),
                },
            )
        })
        .collect();
    translate_inner(lang, &message.key, &params)
}

/// The display text of a command error in `lang`.
pub fn translate_error(error: &CommandError, lang: Lang) -> String {
    let text = match error {
        CommandError::Database { text, .. }
        | CommandError::Validation { text, .. }
        | CommandError::NotFound { text, .. }
        | CommandError::Conflict { text, .. }
        | CommandError::Unauthorized { text, .. }
        | CommandError::Forbidden { text, .. }
        | CommandError::Render { text, .. } => text,
    };
    translate_message(text, lang)
}

/// An integer with thousands separators: `10,000` (en) or `10.000` (id).
pub fn count_format(lang: Lang, n: f64) -> String {
    let sep = if lang == Lang::Id { '.' } else { ',' };
    if n.fract() == 0.0 && n.is_finite() && n.abs() < 1e15 {
        let v = n as i64;
        let digits = v.unsigned_abs().to_string();
        let mut out = String::new();
        if v < 0 {
            out.push('-');
        }
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(sep);
            }
            out.push(ch);
        }
        out
    } else {
        format_fixed(lang, n, 3)
            .trim_end_matches(['.', ','])
            .to_owned()
    }
}

/// A number with exactly `digits` decimals: `4.5` (en) or `4,5` (id).
pub fn format_fixed(lang: Lang, n: f64, digits: usize) -> String {
    let raw = format!("{n:.digits$}", digits = digits);
    let grouped = group_integer(lang, &raw);
    if lang == Lang::Id {
        grouped.replace('.', ",")
    } else {
        grouped
    }
}

fn group_integer(lang: Lang, raw: &str) -> String {
    let sep = if lang == Lang::Id { '.' } else { ',' };
    let (sign, rest) = match raw.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", raw),
    };
    let (int, frac) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let mut out = String::from(sign);
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(ch);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    out
}

const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTHS_ID: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

fn local_date(ms: f64) -> Option<time::OffsetDateTime> {
    if !ms.is_finite() || ms.abs() > 8_640_000_000_000_000.0 {
        return None;
    }
    let t = time::OffsetDateTime::from_unix_timestamp_nanos((ms * 1_000_000.0) as i128).ok()?;
    Some(t.to_offset(kemxtri_host::startup::local_now().offset()))
}

/// Short month name for a 1-based month in `lang`.
pub fn month_short(lang: Lang, month: u8) -> &'static str {
    let months = if lang == Lang::Id {
        &MONTHS_ID
    } else {
        &MONTHS_EN
    };
    months[(month.saturating_sub(1) as usize).min(11)]
}

/// A day and short month for chart axes: `24 Nov` in both locales.
pub fn day_month(ms: f64, lang: Lang) -> String {
    match local_date(ms) {
        Some(t) => format!("{} {}", t.day(), month_short(lang, u8::from(t.month()))),
        None => "—".into(),
    }
}

/// A date and time: `24 Nov 2026, 09:05` (en) or `24 Nov 2026, 09.05` (id).
pub fn date_time(ms: Option<f64>, lang: Lang) -> String {
    match ms.and_then(local_date) {
        Some(t) => {
            let months = if lang == Lang::Id {
                &MONTHS_ID
            } else {
                &MONTHS_EN
            };
            let sep = if lang == Lang::Id { '.' } else { ':' };
            let (h, m) = (t.hour(), t.minute());
            format!(
                "{} {} {:04}, {:02}{sep}{:02}",
                t.day(),
                months[(u8::from(t.month()) - 1) as usize],
                t.year(),
                h,
                m
            )
        }
        None => "—".into(),
    }
}

/// A file size: `840 B`, `12 KB` or `12.4 MB` (en) / `12,4 MB` (id).
pub fn bytes(size: Option<f64>, lang: Lang) -> String {
    let Some(size) = size else {
        return "—".into();
    };
    if size < 1024.0 {
        return format!("{} B", size as i64);
    }
    let kb = size / 1024.0;
    if kb < 1024.0 {
        return format!("{} KB", kb.round() as i64);
    }
    format!("{} MB", format_fixed(lang, kb / 1024.0, 1))
}
