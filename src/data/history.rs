// SPDX-License-Identifier: GPL-3.0-only
//! The calculator's history (History.kt, HistoryEntry.kt, HistoryCsv.kt), kept encrypted in
//! history.json in SumCtrl's private storage. Newest first, at most 500 sums.

use serde::{Deserialize, Serialize};

use crate::data::dec::Dec;
use crate::data::numfmt::NumFmt;
use crate::data::render;
use crate::data::store::{Store, Stored};
use crate::events::Event;

pub const MAX: usize = 500;
pub const NOTE_MAX: usize = 200;

/// One finished sum: the keys typed, the exact result (a plain decimal string) and an optional note.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HistoryEntry {
    pub id: i64,
    pub time: i64,
    pub tokens: Vec<String>,
    pub result: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
pub struct History(pub Vec<HistoryEntry>);

impl Stored for History {
    fn merge(current: Self, old: Vec<Self>, recovered: bool) -> Self {
        // Anything added while the file was still loading stays on top.
        let mut seen = std::collections::HashSet::new();
        let mut merged: Vec<HistoryEntry> = current.0.into_iter().chain(old.into_iter().flat_map(|h| h.0)).filter(|e| seen.insert(e.id)).collect();
        if recovered {
            merged.sort_by(|a, b| b.time.cmp(&a.time));
        }
        merged.truncate(MAX);
        History(merged)
    }
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

pub static STORE: Store<History> = Store::new("history.json", Event::History);

pub fn entries() -> Vec<HistoryEntry> {
    STORE.get().0
}

pub fn add(tokens: Vec<String>, result: String) {
    let now = crate::data::paths::now_ms();
    let mut cur = entries();
    // The same sum twice in a row is kept once.
    if cur.first().is_some_and(|e| e.tokens == tokens && e.result == result) {
        return;
    }
    // Ids stay unique even for two sums in the same millisecond.
    let id = cur.first().map(|e| e.id + 1).unwrap_or(0).max(now);
    cur.insert(0, HistoryEntry { id, time: now, tokens, result, note: None });
    cur.truncate(MAX);
    STORE.save(History(cur), false);
}

pub fn remove(id: i64) {
    STORE.update(|h| h.0.retain(|e| e.id != id));
}

/// Sets or (with a blank [note]) removes the note on one sum.
pub fn set_note(id: i64, note: &str) {
    let n: String = note.trim().chars().take(NOTE_MAX).collect();
    STORE.update(|h| {
        for e in h.0.iter_mut().filter(|e| e.id == id) {
            e.note = if n.is_empty() { None } else { Some(n.clone()) };
        }
    });
}

/// Deletes the history, and any earlier history kept aside because it couldn't be opened.
pub fn clear() {
    STORE.save(History::default(), true);
}

// ---------- CSV ----------

/// The history as a CSV file (RFC 4180, CRLF line ends), oldest first. Numbers with a point and no
/// grouping so every spreadsheet reads them the same way; the sum as SumCtrl shows it.
pub fn csv(list: &[HistoryEntry], header: [&str; 4]) -> String {
    let plain = NumFmt::new('.', None, "EUR");
    let mut sb = String::new();
    sb.push_str(&header.iter().map(|h| field(h)).collect::<Vec<_>>().join(","));
    sb.push_str("\r\n");
    let mut sorted: Vec<&HistoryEntry> = list.iter().collect();
    sorted.sort_by_key(|e| e.time);
    for e in sorted {
        let time = gtk::glib::DateTime::from_unix_local(e.time / 1000).ok().and_then(|d| d.format("%Y-%m-%d %H:%M:%S").ok()).map(|s| s.to_string()).unwrap_or_default();
        // The sum keeps its real minus sign (−), so a spreadsheet never reads it as a formula.
        let sum = render::tokens(&e.tokens, &plain);
        let result = Dec::parse(&e.result).map(|v| if v.is_zero() { "0".into() } else { v.strip_trailing_zeros().to_plain_string() }).unwrap_or_else(|| e.result.clone());
        let row = [time, sum, result, e.note.clone().unwrap_or_default()];
        sb.push_str(&row.iter().map(|x| field(x)).collect::<Vec<_>>().join(","));
        sb.push_str("\r\n");
    }
    sb
}

pub fn field(s: &str) -> String {
    // A leading =, +, -, @, tab or carriage return could make a spreadsheet run the cell as a
    // formula; such text gets a quote in front (numbers excepted).
    let safe = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) && Dec::parse(s).is_none() { format!("'{s}") } else { s.to_string() };
    if safe.contains([',', '"', '\n', '\r']) { format!("\"{}\"", safe.replace('"', "\"\"")) } else { safe }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_fields() {
        assert_eq!(field("=SUM(A1)"), "'=SUM(A1)");
        assert_eq!(field("-12.5"), "-12.5");
        assert_eq!(field("a,b"), "\"a,b\"");
        assert_eq!(field("say \"hi\""), "\"say \"\"hi\"\"\"");
        let e = HistoryEntry { id: 1, time: 0, tokens: vec!["1".into(), "+".into(), "2".into()], result: "3.000".into(), note: Some("x, y".into()) };
        let text = csv(&[e], ["Time", "Sum", "Result", "Note"]);
        assert!(text.starts_with("Time,Sum,Result,Note\r\n"));
        assert!(text.contains(",1 + 2,3,\"x, y\"\r\n"));
    }

    #[test]
    fn android_json() {
        let h: History = serde_json::from_str(r#"[{"id":5,"time":5,"tokens":["2","×","3"],"result":"6"}]"#).unwrap();
        assert_eq!(h.0[0].note, None);
        assert_eq!(h.0[0].tokens[1], "×");
    }
}
