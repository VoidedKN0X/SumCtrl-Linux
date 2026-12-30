// SPDX-License-Identifier: GPL-3.0-only
//! The data key (DataKeyStore.kt, SealedFile.kt): a random AES-256 key kept in the keyring
//! (gnome-keyring, through the Secret Service), which encrypts the history and the memory and named
//! values at rest (AES-256-GCM). It works without a PIN and is separate from the app lock.
//!
//! A new key is only made when the keyring answered and has none; when the keyring can't be
//! reached (or is locked), there is no key for now and nothing is overwritten.

use std::sync::Mutex;

use aes_gcm::aead::{Aead, KeyInit};
use rand::RngCore;

use super::guard::{self, Secret};

const MAGIC: &[u8] = b"SUMCTRL-REST1\n";

static KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);
/// One look-up (and at most one new key) at a time: the history and the values load together.
static GETTING: Mutex<()> = Mutex::new(());

/// Keyring calls give up after this: a keyring that never answers must not leave the app waiting for ever. Every step
/// has its own limit in guard.rs: 15 s for an answer, two minutes for the question about the keyring's password, so there
/// is time to type it. (15 s for all of it closed that question under who was still typing.)
const KEYRING_WAIT: std::time::Duration = std::time::Duration::from_secs(150);

enum Found {
    Key([u8; 32]),
    None,
    Error,
}

/// The keyring item, through the series' one keyring function. None: no answer in time, or it refused.
async fn keyring(what: Secret) -> Option<Option<Vec<u8>>> {
    tokio::time::timeout(KEYRING_WAIT, guard::keyring(crate::app_id(), "data-key", what)).await.ok()?.ok()
}

async fn fetch() -> Found {
    match keyring(Secret::GetKey).await {
        Some(Some(s)) => <[u8; 32]>::try_from(&s[..]).map(Found::Key).unwrap_or(Found::Error),
        Some(None) => Found::None,
        None => Found::Error,
    }
}

/// Never in the place of a key that is there (the caller reads it back).
async fn store(key: [u8; 32]) -> bool {
    keyring(Secret::PutNew { label: "SumCtrl data key".into(), value: key.to_vec() }).await.is_some()
}

/// The data key; with [create], one is made when the keyring has none. Call on a worker thread.
pub fn get(create: bool) -> Option<[u8; 32]> {
    // Unit tests never touch the keyring.
    #[cfg(test)]
    if cfg!(test) {
        return Some([9; 32]);
    }
    if crate::hook!("SUMCTRL_NO_KEYRING").ok().is_some() {
        return None;
    }
    let _one_at_a_time = GETTING.lock().unwrap();
    if let Some(k) = *KEY.lock().unwrap() {
        return Some(k);
    }
    let found = crate::rt::block_on(fetch());
    let key = match found {
        Found::Key(k) => Some(k),
        Found::None if create => {
            let mut k = [0u8; 32];
            rand::thread_rng().fill_bytes(&mut k);
            // Only used once it's safely in the keyring.
            if crate::rt::block_on(store(k)) && matches!(crate::rt::block_on(fetch()), Found::Key(x) if x == k) { Some(k) } else { None }
        }
        _ => None,
    };
    match key {
        Some(k) => {
            *KEY.lock().unwrap() = Some(k);
            // What was put aside meanwhile comes back.
            if MISSED.swap(false, std::sync::atomic::Ordering::SeqCst) {
                std::thread::spawn(super::store::recover_now);
            }
        }
        None => MISSED.store(true, std::sync::atomic::Ordering::SeqCst),
    }
    key
}

/// The keyring was asked for the key and didn't give it.
static MISSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn missed() -> bool {
    MISSED.load(std::sync::atomic::Ordering::SeqCst)
}

/// "Try again": the keyring may show the question for its password once more, also after a "no".
pub fn try_now() {
    std::thread::spawn(|| {
        guard::ask_again();
        get(false);
    });
}

/// [later] is waiting for the keyring.
static LATER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Something was written as an ordinary file because the keyring didn't answer: [seal] runs as soon as it does.
pub fn later(seal: fn()) {
    use std::sync::atomic::Ordering::SeqCst;
    if cfg!(test) || LATER.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let mut wait = 20;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            if get(true).is_some() {
                break;
            }
            wait = (wait * 2).min(600);
        }
        LATER.store(false, SeqCst);
        seal();
    });
}

/// The app closes: one more try for what still waits in [later], for three seconds at most.
pub fn last_try(seal: fn()) {
    if !LATER.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        if get(true).is_some() {
            seal();
        }
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(3));
}

/// What goes to the disk for [plain]: encrypted with [key]; without one as it is, but never over the encrypted file
/// [now] on the disk (that would put everything from before there in the open).
pub fn for_disk(key: Option<[u8; 32]>, now: Option<&[u8]>, plain: Vec<u8>) -> Option<Vec<u8>> {
    match key.and_then(|k| seal(&k, &plain)) {
        Some(sealed) => Some(sealed),
        None if now.is_some_and(is_sealed) => None,
        None => Some(plain),
    }
}

pub fn is_sealed(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

pub fn seal(key: &[u8; 32], plain: &[u8]) -> Option<Vec<u8>> {
    let c = aes_gcm::Aes256Gcm::new_from_slice(key).ok()?;
    let mut iv = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut iv);
    let nonce = aes_gcm::Nonce::try_from(&iv[..]).ok()?;
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&iv);
    out.extend(c.encrypt(&nonce, plain).ok()?);
    // Checked before it's used: what's written must open again.
    if open(key, &out).as_deref() != Some(plain) {
        return None;
    }
    Some(out)
}

pub fn open(key: &[u8; 32], sealed: &[u8]) -> Option<Vec<u8>> {
    let body = sealed.strip_prefix(MAGIC)?;
    if body.len() < 28 {
        return None;
    }
    let c = aes_gcm::Aes256Gcm::new_from_slice(key).ok()?;
    let nonce = aes_gcm::Nonce::try_from(&body[..12]).ok()?;
    c.decrypt(&nonce, &body[12..]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_in_the_open_over_what_is_encrypted() {
        let k = [7u8; 32];
        let sealed = seal(&k, b"old").unwrap();
        assert_eq!(for_disk(None, None, b"new".to_vec()).unwrap(), b"new");
        assert_eq!(for_disk(None, Some(b"[]"), b"new".to_vec()).unwrap(), b"new");
        assert!(for_disk(None, Some(&sealed), b"old and new".to_vec()).is_none());
        for now in [None, Some(&b"[]"[..]), Some(&sealed[..])] {
            assert_eq!(open(&k, &for_disk(Some(k), now, b"new".to_vec()).unwrap()).unwrap(), b"new");
        }
    }

    #[test]
    fn seal_open() {
        let k = [7u8; 32];
        let s = seal(&k, b"hello").unwrap();
        assert!(is_sealed(&s));
        assert_eq!(open(&k, &s).unwrap(), b"hello");
        assert!(open(&[8u8; 32], &s).is_none());
        let mut bad = s.clone();
        let n = bad.len() - 1;
        bad[n] ^= 1;
        assert!(open(&k, &bad).is_none());
        assert!(!is_sealed(b"[{\"id\":1}]"));
    }
}
