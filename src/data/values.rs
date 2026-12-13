// SPDX-License-Identifier: GPL-3.0-only
//! The calculator's memory (M+, M−, MR, MC) and named values (Values.kt), kept encrypted in
//! values.json, like the history.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::data::dec::Dec;
use crate::data::engine;
use crate::data::store::{Store, Stored};
use crate::events::Event;

pub const NAME_MAX: usize = 16;

/// A number saved under a name; [value] is the exact plain decimal string.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct NamedValue {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StoredValues {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<String>,
    pub values: Vec<NamedValue>,
}

fn sorted(mut v: Vec<NamedValue>) -> Vec<NamedValue> {
    v.sort_by_key(|x| x.name.to_lowercase());
    v
}

impl Stored for StoredValues {
    fn merge(current: Self, old: Vec<Self>, _recovered: bool) -> Self {
        let mut merged = current;
        for o in old {
            let names: std::collections::HashSet<String> = merged.values.iter().map(|v| v.name.to_lowercase()).collect();
            let mut vals = merged.values.clone();
            vals.extend(o.values.into_iter().filter(|v| !names.contains(&v.name.to_lowercase())));
            merged = StoredValues { memory: merged.memory.or(o.memory), values: sorted(vals) };
        }
        merged
    }
    fn is_empty(&self) -> bool {
        self.memory.is_none() && self.values.is_empty()
    }
}

pub static STORE: Store<StoredValues> = Store::new("values.json", Event::Values);

pub fn state() -> StoredValues {
    STORE.get()
}

/// The memory and every named value, keyed the way the engine looks them up.
pub fn lookup() -> HashMap<String, Dec> {
    let s = state();
    let mut m = HashMap::new();
    for v in &s.values {
        if let Some(d) = Dec::parse(&v.value) {
            m.insert(v.name.clone(), d);
        }
    }
    if let Some(d) = s.memory.as_deref().and_then(Dec::parse) {
        m.insert(engine::MEMORY.to_string(), d);
    }
    m
}

pub fn memory() -> Option<Dec> {
    state().memory.as_deref().and_then(Dec::parse)
}

/// M+ (or M− with a negative [v]).
pub fn add_to_memory(v: &Dec) {
    let now = memory().unwrap_or_else(Dec::zero);
    let m = now.add_mc(v).to_plain_string();
    STORE.update(|s| s.memory = Some(m));
}

/// MC.
pub fn clear_memory() {
    STORE.update(|s| s.memory = None);
}

/// Saves [v] under [name], replacing a value of the same name (names compared without case).
pub fn put(name: &str, v: &Dec) {
    let (name, value) = (name.to_string(), v.to_plain_string());
    STORE.update(|s| {
        let mut rest: Vec<NamedValue> = s.values.iter().filter(|x| x.name.to_lowercase() != name.to_lowercase()).cloned().collect();
        rest.push(NamedValue { name, value });
        s.values = sorted(rest);
    });
}

pub fn remove(name: &str) {
    let name = name.to_string();
    STORE.update(|s| s.values.retain(|x| x.name != name));
}

/// Deletes the memory, every named value and any earlier values kept aside.
pub fn clear() {
    STORE.save(StoredValues::default(), true);
}

const RESERVED: [&str; 14] = ["e", "m", "ans", "pi", "π", "sin", "cos", "tan", "asin", "acos", "atan", "ln", "log", "mod"];

/// A letter, then letters, digits or "_", at most [NAME_MAX], not a key's name.
pub fn valid_name(name: &str) -> bool {
    let n = name.chars().count();
    (1..=NAME_MAX).contains(&n) && name.chars().next().is_some_and(|c| c.is_alphabetic()) && name.chars().all(|c| c.is_alphanumeric() || c == '_') && !RESERVED.contains(&name.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(valid_name("rate"));
        assert!(valid_name("rent_2"));
        assert!(!valid_name("2rent"));
        assert!(!valid_name("Ans"));
        assert!(!valid_name("sin"));
        assert!(!valid_name("a b"));
        assert!(!valid_name("abcdefghijklmnopq"));
    }

    #[test]
    fn merge() {
        let cur = StoredValues { memory: None, values: vec![NamedValue { name: "b".into(), value: "1".into() }] };
        let old = StoredValues { memory: Some("5".into()), values: vec![NamedValue { name: "B".into(), value: "2".into() }, NamedValue { name: "a".into(), value: "3".into() }] };
        let m = StoredValues::merge(cur, vec![old], false);
        assert_eq!(m.memory.as_deref(), Some("5"));
        assert_eq!(m.values.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(m.values[1].value, "1");
    }
}
