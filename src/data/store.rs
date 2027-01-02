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
    /// Cleared just now, and the files aren't gone yet (how many times): nothing old comes back.
    cleared: u32,
}

pub struct Store<T> {
    file: &'static str,
    event: Event,
    inner: Mutex<Option<Inner<T>>>,
    /// Held while the file is read or written, so saves happen one after another.
    io: Mutex<()>,
}

fn dir() -> PathBuf {
    #[cfg(test)]
    return tests::dir();
    #[cfg(not(test))]
    paths::files_dir()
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
        let i = g.get_or_insert_with(|| Inner { value: T::default(), loaded: false, blocked: false, aside: false, cleared: 0 });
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
        dir().join(self.file)
    }

    /// Reads the file on a worker thread (once per run).
    pub fn load(&'static self) {
        std::thread::spawn(move || {
            self.wait_for_key();
            let _io = self.io.lock().unwrap();
            self.load_locked();
        });
    }

    /// The keyring's question can stay up for two minutes: waited for before [io] is taken, so clearing and "Forgot
    /// PIN?" don't wait for it. (After that the key is known, or the keyring is not asked again.)
    fn wait_for_key(&self) {
        if self.path().symlink_metadata().is_ok() || !self.aside_files().is_ok_and(|v| v.is_empty()) {
            keys::get(false);
        }
    }

    /// Changes the data now, in one step, and saves it in the background. (`f` must not call the store.)
    pub fn update(&'static self, f: impl FnOnce(&mut T)) {
        self.with(|i| f(&mut i.value));
        events::send(self.event);
        std::thread::spawn(move || {
            self.wait_for_key();
            let _io = self.io.lock().unwrap();
            self.load_locked();
            // Always the newest data, whatever order the saves run in.
            crate::saved::tell(if !self.with(|i| i.blocked) && self.write(&self.get()) { Ok(()) } else { Err(()) });
        });
    }

    /// Empties it now, and deletes the file and anything kept aside in the background. What is still being read or
    /// brought back meanwhile doesn't come back.
    pub fn clear(&'static self) {
        self.with(|i| {
            i.value = T::default();
            i.cleared += 1;
        });
        events::send(self.event);
        std::thread::spawn(move || {
            let _io = self.io.lock().unwrap();
            for f in self.aside_files().unwrap_or_default() {
                let _ = std::fs::remove_file(f);
            }
            let aside = !self.aside_files().is_ok_and(|v| v.is_empty());
            let gone = remove(&self.path());
            let new = self.with(|i| {
                i.aside = aside;
                i.cleared -= 1;
                // Nothing of the file is wanted any more, also when it wasn't read yet.
                if gone {
                    i.loaded = true;
                    i.blocked = false;
                }
                i.value.clone()
            });
            // (What was added since.)
            crate::saved::tell(if gone && (new.is_empty() || self.write(&new)) { Ok(()) } else { Err(()) });
            events::send(self.event);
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
        let gone = copies & intact::forget(&dir());
        self.with(|i| {
            i.value = T::default();
            i.loaded = true;
            i.aside = !gone;
            i.blocked = false;
        });
        events::send(self.event);
        gone
    }

    fn load_locked(&self) {
        if self.with(|i| std::mem::replace(&mut i.loaded, true)) {
            return;
        }
        let recovered = self.recover_aside();
        let from_file = self.read_file();
        self.join(recovered, from_file);
    }

    /// The key is there after all: what was put aside in this run comes back now, not only after the next start.
    fn recover(&self) {
        let _io = self.io.lock().unwrap();
        // (Else it still loads, and finds it by itself.)
        if self.with(|i| i.loaded && i.aside && !i.blocked) {
            self.join(self.recover_aside(), None);
        }
    }

    /// [recovered] and [from_file] into what is there. The files of [recovered] go only when what is written holds them.
    fn join(&self, recovered: Vec<(PathBuf, T)>, from_file: Option<T>) {
        let mut old: Vec<T> = from_file.into_iter().collect();
        old.extend(recovered.iter().map(|(_, v)| v.clone()));
        let any_recovered = !recovered.is_empty();
        // What was merged, itself: a change made since is saved by its own thread, on top of this.
        let merged = self.with(|i| {
            if i.cleared > 0 {
                return None;
            }
            if !old.is_empty() {
                let cur = std::mem::take(&mut i.value);
                i.value = T::merge(cur, old, any_recovered);
            }
            (any_recovered && !i.blocked).then(|| i.value.clone())
        });
        if merged.is_some_and(|v| self.write(&v)) {
            for (f, _) in &recovered {
                let _ = std::fs::remove_file(f);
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
        let dir = dir();
        let mut aside = dir.join(format!("{}.unreadable", self.file));
        if aside.exists() {
            aside = dir.join(format!("{}.unreadable.{}", self.file, paths::now_ms()));
        }
        std::fs::rename(self.path(), aside).is_ok()
    }

    fn aside_files(&self) -> std::io::Result<Vec<PathBuf>> {
        kept_copies(&dir(), self.file)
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

/// The keyring answers after all.
pub fn recover_now() {
    crate::data::history::STORE.recover();
    crate::data::values::STORE.recover();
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
    use std::time::Duration;

    pub fn dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("sumctrl-store-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[derive(Clone, Default, PartialEq, Debug, Serialize, serde::Deserialize)]
    struct Words(Vec<String>);
    impl Stored for Words {
        fn merge(current: Self, old: Vec<Self>, _: bool) -> Self {
            Words(current.0.into_iter().chain(old.into_iter().flat_map(|w| w.0)).collect())
        }
        fn is_empty(&self) -> bool {
            self.0.is_empty()
        }
    }
    fn words(w: &[&str]) -> Words {
        Words(w.iter().map(|x| x.to_string()).collect())
    }
    /// [Store::erase] also removes the unfinished files of the other stores in the folder, as "Forgot PIN?" should:
    /// one test at a time.
    fn alone() -> std::sync::MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// A list put aside, as it comes back.
    fn aside(s: &Store<Words>, w: &Words) -> Vec<(PathBuf, Words)> {
        let f = dir().join(format!("{}.unreadable", s.file));
        std::fs::write(&f, keys::seal(&keys::get(false).unwrap(), &serde_json::to_vec(w).unwrap()).unwrap()).unwrap();
        s.with(|i| (i.loaded, i.aside) = (true, true));
        let v = s.recover_aside();
        assert_eq!(v.len(), 1);
        v
    }
    fn on_disk(s: &Store<Words>) -> Option<Words> {
        let b = std::fs::read(s.path()).ok()?;
        s.decode(&keys::open(&keys::get(false).unwrap(), &b)?)
    }
    /// The threads that save have run.
    fn settled(s: &Store<Words>, f: impl Fn(&Store<Words>) -> bool) {
        for _ in 0..200 {
            if f(s) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(100));
        drop(s.io.lock().unwrap());
    }

    #[test]
    fn a_change_while_a_list_comes_back_loses_neither() {
        let _one = alone();
        static S: Store<Words> = Store::new("test-both.json", Event::History);
        let back = aside(&S, &words(&["old"]));
        let (started, wait) = std::sync::mpsc::channel();
        let (joined, done) = std::sync::mpsc::channel::<()>();
        let t = std::thread::spawn(move || {
            S.update(|w| {
                started.send(()).unwrap();
                // (The list comes back now, if it can.)
                let _ = done.recv_timeout(Duration::from_millis(300));
                w.0.insert(0, "new".into());
            })
        });
        wait.recv().unwrap();
        {
            let _io = S.io.lock().unwrap();
            S.join(back, None);
        }
        let _ = joined.send(());
        t.join().unwrap();
        settled(&S, |s| on_disk(s).is_some_and(|w| w.0.len() == 2));
        assert_eq!(S.get(), words(&["new", "old"]));
        assert_eq!(on_disk(&S), Some(words(&["new", "old"])));
        assert!(S.aside_files().unwrap().is_empty() && !S.set_aside());
        assert!(S.erase());
    }

    #[test]
    fn cleared_while_a_list_comes_back_stays_empty() {
        let _one = alone();
        static S: Store<Words> = Store::new("test-clear.json", Event::History);
        let back = aside(&S, &words(&["old"]));
        S.with(|i| i.value = words(&["now"]));
        assert!(S.write(&S.get()));
        {
            // (It is being read.)
            let _io = S.io.lock().unwrap();
            S.clear();
            std::thread::sleep(Duration::from_millis(100));
            S.join(back, None);
        }
        settled(&S, |s| !s.path().exists());
        assert_eq!(S.get(), words(&[]));
        assert!(!S.path().exists() && S.aside_files().unwrap().is_empty() && !S.set_aside());
        // What is added after that is kept, and only that.
        S.update(|w| w.0.push("later".into()));
        settled(&S, |s| s.path().exists());
        assert_eq!((S.get(), on_disk(&S)), (words(&["later"]), Some(words(&["later"]))));
        assert!(S.erase());
    }

    #[test]
    fn cleared_before_it_was_read_stays_empty() {
        let _one = alone();
        static S: Store<Words> = Store::new("test-unread.json", Event::History);
        assert!(S.write(&words(&["old"])));
        S.clear();
        settled(&S, |s| !s.path().exists());
        S.load();
        S.update(|w| w.0.push("new".into()));
        settled(&S, |s| s.path().exists());
        assert_eq!((S.get(), on_disk(&S)), (words(&["new"]), Some(words(&["new"]))));
        assert!(S.erase());
    }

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
