// SPDX-License-Identifier: GPL-3.0-only
//! Dates and times as the Android app shows them, in the app's language.

use gtk::glib;

use crate::data::workmath::{civil_from_days, weekday, Day};
use crate::i18n::{lang, plural, t};

fn month(m: u32, short: bool) -> &'static str {
    let i = (m.clamp(1, 12) - 1) as usize;
    if short {
        match lang() {
            "nl" => ["jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec"][i],
            "fr" => ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."][i],
            "de" => ["Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.", "Nov.", "Dez."][i],
            _ => ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][i],
        }
    } else {
        match lang() {
            "nl" => ["januari", "februari", "maart", "april", "mei", "juni", "juli", "augustus", "september", "oktober", "november", "december"][i],
            "fr" => ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"][i],
            "de" => ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"][i],
            _ => ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][i],
        }
    }
}

fn weekday_name(wd: u32) -> &'static str {
    let i = (wd.clamp(1, 7) - 1) as usize;
    match lang() {
        "nl" => ["maandag", "dinsdag", "woensdag", "donderdag", "vrijdag", "zaterdag", "zondag"][i],
        "fr" => ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"][i],
        "de" => ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"][i],
        _ => ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][i],
    }
}

/// A date for the month to pick from: %A, %B, %-d and %Y, the names in the app's language. (GLib takes them from the C
/// library, which on postmarketOS only knows English.)
pub fn format_date(d: &gtk::glib::DateTime, pattern: &str) -> String {
    pattern.replace("%A", weekday_name(d.day_of_week() as u32)).replace("%B", month(d.month() as u32, false)).replace("%-d", &d.day_of_month().to_string()).replace("%Y", &d.year().to_string())
}

/// A day in full (FormatStyle.FULL): "Monday, 14 December 2026", "maandag 14 december 2026".
pub fn date_full(z: Day) -> String {
    let (y, m, d) = civil_from_days(z);
    let wd = weekday_name(weekday(z));
    match lang() {
        "nl" => format!("{wd} {d} {} {y}", month(m, false)),
        "fr" => format!("{wd} {d} {} {y}", month(m, false)),
        "de" => format!("{wd}, {d}. {} {y}", month(m, false)),
        _ => format!("{wd}, {d} {} {y}", month(m, false)),
    }
}

/// How long ago (DateUtils.getRelativeTimeSpanString with minutes): "5 minutes ago", "Yesterday",
/// "3 days ago", then the date.
pub fn relative(ms: i64) -> String {
    let now = crate::data::paths::now_ms();
    let diff = (now - ms).max(0) / 1000;
    if diff < 60 {
        return t("Just now").to_string();
    }
    if diff < 3600 {
        let n = diff / 60;
        return plural(n, "{n} minute ago", "{n} minutes ago", &[]);
    }
    let (Ok(d), Ok(today)) = (glib::DateTime::from_unix_local(ms / 1000), glib::DateTime::now_local()) else { return String::new() };
    let day = |x: &glib::DateTime| crate::data::workmath::days_from_civil(x.year() as i64, x.month() as u32, x.day_of_month() as u32);
    let days = day(&today) - day(&d);
    if diff < 86_400 && days == 0 {
        let n = diff / 3600;
        return plural(n, "{n} hour ago", "{n} hours ago", &[]);
    }
    if days == 1 {
        return t("Yesterday").to_string();
    }
    if days < 7 {
        return plural(days, "{n} day ago", "{n} days ago", &[]);
    }
    if d.year() == today.year() {
        format!("{} {}", d.day_of_month(), month(d.month() as u32, true))
    } else {
        format!("{} {} {}", d.day_of_month(), month(d.month() as u32, true), d.year())
    }
}

/// Today's date as yyyy-mm-dd (file names).
pub fn today_iso() -> String {
    glib::DateTime::now_local().ok().and_then(|d| d.format("%Y-%m-%d").ok()).map(|s| s.to_string()).unwrap_or_default()
}
