// SPDX-License-Identifier: GPL-3.0-only
//! A small JSON file in SumCtrl's private storage, encrypted at rest with the data key
//! (HistoryRepository / ValuesRepository in the Android app). Used for the history and for the
//! memory and named values.
//!
//! - Without a data key (no keyring), the ordinary file is read and written; an ordinary file that
//!   reads fine is replaced by its encrypted copy once there is a key.
//! - An encrypted file that can't be opened is never overwritten or deleted by a save: it is moved
//!   aside as `<file>.unreadable`, a new one starts, and it is merged back when it opens at a later
//!   start. Only clearing deletes it.
//! - The file is always read before it's first written, so a save can't replace what wasn't
//!   loaded yet. File work happens on worker threads; screens hear about changes through events.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::data::{keys, paths};
use crate::events::{self, Event};

pub trait Stored: Clone + Send + Default + Serialize + DeserializeOwned + 'static {
    /// [current] (typed while the file was loading) with what was read: [recovered] when some of it
    /// came back from a file that was set aside.
    fn merge(current: Self, old: Vec<Self>, recovered: bool) -> Self;
    fn is_empty(&self) -> bool;
}

struct Inner<T> {
    value: T,
    loaded: bool,
    blocked: bool,
    aside: bool,
}

pub struct Store<T> {
    file: &'static str,
    event: Event,
    inner: Mutex<Option<Inner<T>>>,
    /// Held while the file is read or written, so saves happen one after another.
    io: Mutex<()>,
}

impl<T: Stored> Store<T> {
    pub const fn new(file: &'static str, event: Event) -> Self {
        Store { file, event, inner: Mutex::new(None), io: Mutex::new(()) }
    }

    fn with<R>(&self, f: impl FnOnce(&mut Inner<T>) -> R) -> R {
        let mut g = self.inner.lock().unwrap();
        let i = g.get_or_insert_with(|| Inner { value: T::default(), loaded: false, blocked: false, aside: false });
        f(i)
    }

    pub fn get(&self) -> T {
        self.with(|i| i.value.clone())
    }

    /// Earlier, encrypted data that can't be opened is being kept aside.
    pub fn set_aside(&self) -> bool {
        self.with(|i| i.aside)
    }

    fn path(&self) -> PathBuf {
        paths::files_dir().join(self.file)
    }

    /// Reads the file on a worker thread (once per run).
    pub fn load(&'static self) {
        std::thread::spawn(move || {
            let _io = self.io.lock().unwrap();
            self.load_locked();
        });
    }

    /// Changes the data now and saves it in the background. [drop_aside]: clearing also deletes
    /// anything kept aside.
    pub fn save(&'static self, value: T, drop_aside: bool) {
        self.with(|i| i.value = value);
        events::send(self.event);
        std::thread::spawn(move || {
            let _io = self.io.lock().unwrap();
            if drop_aside {
                for f in self.aside_files() {
                    let _ = std::fs::remove_file(f);
                }
                let aside = !self.aside_files().is_empty();
                self.with(|i| {
                    i.aside = aside;
                    i.blocked = false;
                });
            }
            self.load_locked();
            if self.with(|i| i.blocked) {
                return;
            }
            // Always the newest data, whatever order the saves run in.
            let v = self.get();
            self.write(&v);
        });
    }

    /// Deletes the file, and anything kept aside, before it returns ("Forgot PIN?"). False when
    /// something is still there. Call it on a worker thread.
    pub fn erase(&'static self) -> bool {
        let _io = self.io.lock().unwrap();
        for f in self.aside_files() {
            let _ = std::fs::remove_file(f);
        }
        let _ = std::fs::remove_file(self.path());
        let gone = !self.path().exists() && self.aside_files().is_empty();
        self.with(|i| {
            i.value = T::default();
            i.loaded = true;
            i.aside = !gone;
            i.blocked = false;
        });
        events::send(self.event);
        gone
    }

    pub fn update(&'static self, f: impl FnOnce(&mut T)) {
        let mut v = self.get();
        f(&mut v);
        self.save(v, false);
    }

    fn load_locked(&self) {
        if self.with(|i| std::mem::replace(&mut i.loaded, true)) {
            return;
        }
        let recovered = self.recover_aside();
        let from_file = self.read_file();
        let mut old: Vec<T> = from_file.into_iter().collect();
        old.extend(recovered.iter().map(|(_, v)| v.clone()));
        if !old.is_empty() {
            let any_recovered = !recovered.is_empty();
            self.with(|i| {
                let cur = std::mem::take(&mut i.value);
                i.value = T::merge(cur, old, any_recovered);
            });
        }
        if !recovered.is_empty() && !self.with(|i| i.blocked) {
            let v = self.get();
            if self.write(&v) {
                // What they held is in the file now.
                for (f, _) in &recovered {
                    let _ = std::fs::remove_file(f);
                }
            }
        }
        let aside = !self.aside_files().is_empty();
        self.with(|i| i.aside = aside);
        events::send(self.event);
    }

    fn decode(&self, plain: &[u8]) -> Option<T> {
        serde_json::from_slice(plain).ok()
    }

    fn read_file(&self) -> Option<T> {
        let p = self.path();
        let bytes = std::fs::read(&p).ok()?;
        if keys::is_sealed(&bytes) {
            let plain = keys::get(false).and_then(|k| keys::open(&k, &bytes));
            match plain {
                Some(pl) => return self.decode(&pl),
                None => {
                    if !self.move_aside() {
                        self.with(|i| i.blocked = true);
                    }
                    return None;
                }
            }
        }
        let v = self.decode(&bytes)?;
        // An ordinary file becomes an encrypted one (written, read back and compared first).
        if let Some(k) = keys::get(true)
            && let Some(sealed) = keys::seal(&k, &bytes) {
                let _ = paths::write_atomic(&p, &sealed);
            }
        Some(v)
    }

    fn move_aside(&self) -> bool {
        let dir = paths::files_dir();
        let mut aside = dir.join(format!("{}.unreadable", self.file));
        if aside.exists() {
            aside = dir.join(format!("{}.unreadable.{}", self.file, paths::now_ms()));
        }
        std::fs::rename(self.path(), aside).is_ok()
    }

    fn aside_files(&self) -> Vec<PathBuf> {
        let prefix = format!("{}.unreadable", self.file);
        std::fs::read_dir(paths::files_dir())
            .map(|rd| rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && e.file_name().to_string_lossy().starts_with(&prefix)).map(|e| e.path()).collect())
            .unwrap_or_default()
    }

    fn recover_aside(&self) -> Vec<(PathBuf, T)> {
        let files = self.aside_files();
        if files.is_empty() {
            return vec![];
        }
        let Some(key) = keys::get(false) else { return vec![] };
        files
            .into_iter()
            .filter_map(|f| {
                let bytes = std::fs::read(&f).ok()?;
                if !keys::is_sealed(&bytes) {
                    return None;
                }
                let v = self.decode(&keys::open(&key, &bytes)?)?;
                Some((f, v))
            })
            .collect()
    }

    fn write(&self, v: &T) -> bool {
        let p = self.path();
        if v.is_empty() {
            return std::fs::remove_file(&p).is_ok() || !p.exists();
        }
        let Ok(plain) = serde_json::to_vec(v) else { return false };
        let sealed = keys::get(true).and_then(|k| keys::seal(&k, &plain));
        paths::write_atomic(&p, sealed.as_deref().unwrap_or(&plain)).is_ok()
    }
}
