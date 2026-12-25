// SPDX-License-Identifier: GPL-3.0-only
//! SumCtrl's settings (AppSettings.kt), in ~/.config/sumctrl/settings.json. Enum values use the
//! Android app's names.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::intact::{self, State};
use crate::data::paths;

/// The decimal separator shown on the keypad and in results. Typing always accepts both.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DecimalSeparator {
    #[default]
    Phone,
    Comma,
    Point,
}

impl DecimalSeparator {
    pub const ALL: [DecimalSeparator; 3] = [DecimalSeparator::Phone, DecimalSeparator::Comma, DecimalSeparator::Point];
    pub fn name(self) -> &'static str {
        match self {
            DecimalSeparator::Phone => "PHONE",
            DecimalSeparator::Comma => "COMMA",
            DecimalSeparator::Point => "POINT",
        }
    }
}

/// Seconds away before the app lock asks again; -1 = only when the app restarts.
pub const LOCK_TIMEOUTS: [i64; 6] = [0, 60, 300, 900, 3600, -1];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Trig functions in degrees (true) or radians.
    pub degrees: bool,
    /// The scientific keys are shown above the keypad.
    pub scientific: bool,
    /// A short vibration on every key.
    pub key_haptics: bool,
    /// Finished sums are kept in History.
    pub save_history: bool,
    pub decimal_separator: DecimalSeparator,
    /// Thousands grouping in results: 1 234 567.
    pub group_thousands: bool,
    /// ISO 4217 currency for the work tools.
    pub currency: String,
    /// VAT rate the VAT tool starts with, in percent.
    pub vat_rate: String,
    /// Currency tool: from, to, and the rate you typed (1 from = rate to).
    pub fx_from: String,
    pub fx_to: String,
    pub fx_rate: String,
    pub lock_timeout: i64,
    /// System, Light, Dark or Black.
    pub theme: String,
    /// "Colour from wallpaper" (on by default since Ctrl Island): the tones come from the phone's
    /// accent colour instead of SumCtrl's violet. A new key, so the old switch (off by default
    /// before) doesn't carry over, as on Android.
    pub wallpaper_colour: bool,
    pub reduce_transparency: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            degrees: true,
            scientific: false,
            key_haptics: true,
            save_history: true,
            decimal_separator: DecimalSeparator::Phone,
            group_thousands: true,
            currency: "EUR".into(),
            vat_rate: "21".into(),
            fx_from: "EUR".into(),
            fx_to: "USD".into(),
            fx_rate: String::new(),
            lock_timeout: 0,
            theme: "system".into(),
            wallpaper_colour: true,
            reduce_transparency: false,
        }
    }
}

static CACHE: Mutex<Option<Settings>> = Mutex::new(None);

pub fn path() -> std::path::PathBuf {
    paths::config_dir().join("settings.json")
}

fn code3(c: &str) -> bool {
    c.len() == 3
}

/// What can't be read is as it was at first, and what might have been turned off for your privacy stays off. A copy of the file as it
/// was is kept (intact.rs).
fn read_file() -> Settings {
    let (mut s, state) = intact::load_checked::<Settings>(&path());
    if state.suspect() {
        s.save_history = false;
    }
    if state == State::Damaged {
        let _ = intact::write(&path(), &serde_json::to_vec_pretty(&s).unwrap_or_default());
    }
    s
}

pub fn load() -> Settings {
    let mut c = CACHE.lock().unwrap();
    if let Some(s) = c.as_ref() {
        return s.clone();
    }
    let mut s: Settings = read_file();
    let def = Settings::default();
    if !code3(&s.currency) {
        s.currency = def.currency.clone();
    }
    if s.vat_rate.trim().is_empty() {
        s.vat_rate = def.vat_rate.clone();
    }
    if !code3(&s.fx_from) {
        s.fx_from = def.fx_from.clone();
    }
    if !code3(&s.fx_to) {
        s.fx_to = def.fx_to.clone();
    }
    if !LOCK_TIMEOUTS.contains(&s.lock_timeout) {
        s.lock_timeout = 0;
    }
    *c = Some(s.clone());
    s
}

/// Saves a change; returns the settings after it. A failing disk drops the change from the file
/// but never closes the app.
pub fn update(f: impl FnOnce(&mut Settings)) -> Settings {
    let mut s = load();
    f(&mut s);
    *CACHE.lock().unwrap() = Some(s.clone());
    if intact::write(&path(), &serde_json::to_vec_pretty(&s).unwrap_or_default()).is_err() {
        crate::events::send(crate::events::Event::NotSaved);
    }
    s
}

/// Back to the defaults ("Forgot PIN?"): without a file they are. False: the file, or a copy of what couldn't be read, is
/// still there.
pub fn reset() -> bool {
    if !crate::data::store::remove(&path()) {
        return false;
    }
    let all = intact::forget(&paths::config_dir());
    *CACHE.lock().unwrap() = Some(Settings::default());
    all
}
