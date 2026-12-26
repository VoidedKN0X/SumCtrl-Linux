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

use crate::intact;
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

/// Nothing is at [p] any more. (Not to be seen is not gone.)
pub fn remove(p: &std::path::Path) -> bool {
    std::fs::remove_file(p).is_ok() || p.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

/// The copies of [file] in [dir] that are kept because they couldn't be read, of both kinds.
fn kept_copies(dir: &std::path::Path, file: &str) -> std::io::Result<Vec<PathBuf>> {
    let list = match std::fs::read_dir(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        l => l?,
    };
    let prefix = format!("{file}.unreadable");
    let mut v = vec![];
    for e in list {
        let e = e?;
        if e.file_name().to_string_lossy().starts_with(&prefix) {
            v.push(e.path());
        }
    }
    Ok(v)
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

    pub fn path(&self) -> PathBuf {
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
                for f in self.aside_files().unwrap_or_default() {
                    let _ = std::fs::remove_file(f);
                }
                let aside = !self.aside_files().is_ok_and(|v| v.is_empty());
                self.with(|i| {
                    i.aside = aside;
                    i.blocked = false;
                });
            }
            self.load_locked();
            if self.with(|i| i.blocked) {
                crate::saved::tell(Err::<(), ()>(()));
                return;
            }
            // Always the newest data, whatever order the saves run in.
            let v = self.get();
            if !self.write(&v) {
                crate::saved::tell(Err::<(), ()>(()));
            }
        });
    }

    /// Deletes the file, and anything kept aside, before it returns ("Forgot PIN?"). False when
    /// something is still there. Call it on a worker thread.
    pub fn erase(&'static self) -> bool {
        let _io = self.io.lock().unwrap();
        // As long as the file is there it stays whole: with the right PIN it is as it was.
        if !remove(&self.path()) {
            return false;
        }
        // (A folder that can't be listed may still hold copies.)
        let copies = self.aside_files().is_ok_and(|v| v.iter().fold(true, |ok, f| remove(f) & ok));
        let gone = copies & intact::forget(&paths::files_dir());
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
        let aside = !self.aside_files().is_ok_and(|v| v.is_empty());
        self.with(|i| i.aside = aside);
        events::send(self.event);
    }

    fn decode(&self, plain: &[u8]) -> Option<T> {
        serde_json::from_slice(plain).ok()
    }

    /// [plain] is what the file holds. What can't be read of it costs only itself, and a copy of the whole file
    /// is kept (intact.rs); without that copy nothing is written over it.
    fn decode_file(&self, plain: &[u8]) -> Option<T> {
        let (v, state) = intact::parse(&self.path(), plain);
        if state == intact::State::Untouchable {
            self.with(|i| i.blocked = true);
            return None;
        }
        Some(v)
    }

    fn read_file(&self) -> Option<T> {
        let p = self.path();
        let bytes = match intact::bytes(&p) {
            Ok(b) => b?,
            Err(_) => {
                self.with(|i| i.blocked = true);
                return None;
            }
        };
        if keys::is_sealed(&bytes) {
            let plain = keys::get(false).and_then(|k| keys::open(&k, &bytes));
            match plain {
                Some(pl) => return self.decode_file(&pl),
                None => {
                    if !self.move_aside() {
                        self.with(|i| i.blocked = true);
                    }
                    return None;
                }
            }
        }
        let v = self.decode_file(&bytes)?;
        // An ordinary file becomes an encrypted one (written, read back and compared first).
        match keys::get(true) {
            Some(k) => _ = keys::seal(&k, &bytes).map(|sealed| intact::write(&p, &sealed)),
            None => keys::later(seal_now),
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

    fn aside_files(&self) -> std::io::Result<Vec<PathBuf>> {
        kept_copies(&paths::files_dir(), self.file)
    }

    fn recover_aside(&self) -> Vec<(PathBuf, T)> {
        let files = self.aside_files().unwrap_or_default();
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
            return remove(&p);
        }
        let Ok(plain) = serde_json::to_vec(v) else { return false };
        let key = keys::get(true);
        if key.is_none() {
            keys::later(seal_now);
        }
        // (Not to be read is not the same as not there.)
        let Ok(now) = intact::bytes(&p) else { return false };
        keys::for_disk(key, now.as_deref(), plain).is_some_and(|b| intact::write(&p, &b).is_ok())
    }

    /// Encrypts the file when it is still an ordinary one.
    fn seal(&self, key: &[u8; 32]) {
        let _io = self.io.lock().unwrap();
        if let Ok(Some(b)) = intact::bytes(&self.path())
            && !keys::is_sealed(&b)
            && let Some(sealed) = keys::seal(key, &b) {
                let _ = intact::write(&self.path(), &sealed);
            }
    }
}

/// Encrypts what is still an ordinary file (the keyring answers again).
pub fn seal_now() {
    if let Some(key) = keys::get(true) {
        crate::data::history::STORE.seal(&key);
        crate::data::values::STORE.seal(&key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_copies_count_until_they_are_gone() {
        use std::os::unix::fs::PermissionsExt;
        unsafe extern "C" {
            fn setfsuid(uid: u32) -> i32;
        }
        // (Also refused when the tests run as root.)
        unsafe { setfsuid(65534) };
        let mode = |d: &std::path::Path, m| std::fs::set_permissions(d, std::fs::Permissions::from_mode(m)).unwrap();
        let kept = |d: &std::path::Path| kept_copies(d, "history.json");
        let d = std::env::temp_dir().join(format!("sumctrl-kept-{}", std::process::id()));
        assert!(kept(&d).unwrap().is_empty(), "a folder that isn't there holds none");
        std::fs::create_dir_all(&d).unwrap();
        for n in ["history.json", "history.json.unreadable", "history.json.unreadable.17", "history.json.unreadable-20261225-1"] {
            std::fs::write(d.join(n), b"x").unwrap();
        }
        assert_eq!(kept(&d).unwrap().len(), 3);
        // Can't be listed: not the same as none.
        mode(&d, 0o300);
        assert!(kept(&d).is_err());
        mode(&d, 0o500);
        assert!(!remove(&d.join("history.json")) && remove(&d.join("other")));
        mode(&d, 0o700);
        assert!(remove(&d.join("history.json")) && !d.join("history.json").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
