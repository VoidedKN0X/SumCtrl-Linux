// SPDX-License-Identifier: GPL-3.0-only
//! Where SumCtrl keeps things. The history, the memory and named values and the app lock's state
//! live in ~/.local/share/sumctrl (Android's filesDir, readable only by you); settings live in
//! ~/.config/sumctrl.

use std::path::PathBuf;

fn ensure(p: PathBuf) -> PathBuf {
    let _ = std::fs::create_dir_all(&p);
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700));
    p
}

/// Private app storage. SUMCTRL_DATA points it elsewhere (tests and checks on a device).
pub fn files_dir() -> PathBuf {
    if let Ok(d) = crate::hook!("SUMCTRL_DATA") {
        return ensure(PathBuf::from(d));
    }
    ensure(gtk::glib::user_data_dir().join("sumctrl"))
}

pub fn config_dir() -> PathBuf {
    if let Ok(d) = crate::hook!("SUMCTRL_DATA") {
        return ensure(PathBuf::from(d).join("config"));
    }
    ensure(gtk::glib::user_config_dir().join("sumctrl"))
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
