// SPDX-License-Identifier: GPL-3.0-only
//! A SumCtrl settings file (SettingsBackup.kt), the same JSON as the Android app's: how the
//! calculator and numbers look and the work tools' starting values. Never the app lock, its PIN or
//! "Lock again", and never the history, memory or named values. Every field is optional.

use serde::{Deserialize, Serialize};

use crate::data::settings::{DecimalSeparator, Settings};

pub const FORMAT: &str = "sumctrl-settings";
pub const VERSION: i32 = 1;
pub const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Backup {
    pub format: String,
    pub version: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub degrees: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scientific: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_haptics: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_history: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimal_separator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_thousands: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vat_rate: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fx_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fx_to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fx_rate: Option<String>,
    /// Restoring can only turn these on, never off. Kept for files from Android (Linux has no
    /// such switches; see the README).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_screenshots: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_recents: Option<bool>,
}

impl Default for Backup {
    fn default() -> Self {
        Backup {
            format: FORMAT.into(),
            version: VERSION,
            app_version: None,
            created_at: None,
            degrees: None,
            scientific: None,
            key_haptics: None,
            save_history: None,
            decimal_separator: None,
            group_thousands: None,
            currency: None,
            vat_rate: None,
            fx_from: None,
            fx_to: None,
            fx_rate: None,
            hide_screenshots: None,
            hide_recents: None,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum BackupError {
    NotValid,
    TooNew,
}

pub fn export(s: &Settings, now: &str) -> String {
    let b = Backup {
        app_version: Some(env!("CARGO_PKG_VERSION").into()),
        created_at: Some(now.into()),
        degrees: Some(s.degrees),
        scientific: Some(s.scientific),
        key_haptics: Some(s.key_haptics),
        save_history: Some(s.save_history),
        decimal_separator: Some(s.decimal_separator.name().into()),
        group_thousands: Some(s.group_thousands),
        currency: Some(s.currency.clone()),
        vat_rate: Some(s.vat_rate.clone()),
        fx_from: Some(s.fx_from.clone()),
        fx_to: Some(s.fx_to.clone()),
        fx_rate: Some(s.fx_rate.clone()),
        hide_screenshots: Some(false),
        hide_recents: Some(false),
        ..Backup::default()
    };
    serde_json::to_string_pretty(&b).unwrap_or_default()
}

pub fn parse(text: &str) -> Result<Backup, BackupError> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| BackupError::NotValid)?;
    // A file without its "format" isn't a settings file, even if it's JSON.
    if v.get("format").and_then(|f| f.as_str()) != Some(FORMAT) {
        return Err(BackupError::NotValid);
    }
    let b: Backup = serde_json::from_value(v).map_err(|_| BackupError::NotValid)?;
    if b.format != FORMAT {
        return Err(BackupError::NotValid);
    }
    if b.version > VERSION {
        return Err(BackupError::TooNew);
    }
    Ok(b)
}

fn currency(c: &Option<String>) -> Option<String> {
    c.clone().filter(|c| c.len() == 3 && c.chars().all(|ch| ch.is_ascii_uppercase()))
}

fn number(s: &Option<String>, max: usize) -> Option<String> {
    s.clone().filter(|s| s.chars().count() <= max && s.chars().all(|ch| ch.is_ascii_digit() || ch == '.' || ch == ','))
}

/// [b] applied to [cur]: anything missing or out of range stays as it is.
pub fn apply(b: &Backup, cur: &Settings) -> Settings {
    let mut s = cur.clone();
    if let Some(v) = b.degrees {
        s.degrees = v;
    }
    if let Some(v) = b.scientific {
        s.scientific = v;
    }
    if let Some(v) = b.key_haptics {
        s.key_haptics = v;
    }
    if let Some(v) = b.save_history {
        s.save_history = v;
    }
    if let Some(v) = b.decimal_separator.as_deref().and_then(|n| DecimalSeparator::ALL.into_iter().find(|x| x.name() == n)) {
        s.decimal_separator = v;
    }
    if let Some(v) = b.group_thousands {
        s.group_thousands = v;
    }
    if let Some(v) = currency(&b.currency) {
        s.currency = v;
    }
    if let Some(v) = number(&b.vat_rate, 8).filter(|v| !v.is_empty()) {
        s.vat_rate = v;
    }
    if let Some(v) = currency(&b.fx_from) {
        s.fx_from = v;
    }
    if let Some(v) = currency(&b.fx_to) {
        s.fx_to = v;
    }
    if let Some(v) = number(&b.fx_rate, 24) {
        s.fx_rate = v;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut s = Settings::default();
        s.degrees = false;
        s.decimal_separator = DecimalSeparator::Comma;
        s.currency = "GBP".into();
        s.fx_rate = "1,08".into();
        let text = export(&s, "2026-01-02T10:00:00+01:00");
        let back = apply(&parse(&text).unwrap(), &Settings::default());
        assert!(!back.degrees);
        assert_eq!(back.decimal_separator, DecimalSeparator::Comma);
        assert_eq!(back.currency, "GBP");
        assert_eq!(back.fx_rate, "1,08");
    }

    #[test]
    fn android_file() {
        let text = r#"{"format":"sumctrl-settings","version":1,"appVersion":"0.11.0","createdAt":"2026-01-02T10:00","scientific":true,"currency":"usd","vatRate":"6","fxRate":"abc","hideScreenshots":true}"#;
        let s = apply(&parse(text).unwrap(), &Settings::default());
        assert!(s.scientific);
        assert_eq!(s.currency, "EUR");
        assert_eq!(s.vat_rate, "6");
        assert_eq!(s.fx_rate, "");
    }

    #[test]
    fn rejects() {
        assert_eq!(parse("{}"), Err(BackupError::NotValid));
        assert_eq!(parse(r#"{"format":"sumctrl-settings","version":9}"#), Err(BackupError::TooNew));
        assert_eq!(parse("nonsense"), Err(BackupError::NotValid));
    }
}
