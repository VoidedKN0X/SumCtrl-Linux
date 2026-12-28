// SPDX-License-Identifier: GPL-3.0-only
//! SumCtrl for Linux phones: an offline calculator with exact decimal maths, a unit converter and
//! work tools, on GTK4/libadwaita. It never goes online.

/// A test or debug hook from the environment (`SUMCTRL_TAB`, …): only in builds with the
/// `testhooks` feature (and unit tests); release builds don't read (or contain) them.
#[macro_export]
macro_rules! hook {
    ($name:literal) => {{
        #[cfg(any(test, feature = "testhooks"))]
        let v = std::env::var($name);
        #[cfg(not(any(test, feature = "testhooks")))]
        let v: Result<String, std::env::VarError> = Err(std::env::VarError::NotPresent);
        v
    }};
}

mod app;
mod data;
mod events;
mod haptic;
mod i18n;
// (Shared: each app uses the part it needs.)
#[allow(dead_code)]
mod intact;
mod rt;
mod saved;
mod theme;
mod ui;

use adw::prelude::*;
use gtk::{gio, glib};

/// The app id; test runs (SUMCTRL_TEST=1) have their own, so they never talk to the real one
/// (another D-Bus name, other keyring items).
pub fn app_id() -> &'static str {
    if test_mode() { "com.vknxworks.SumCtrl.Test" } else { "com.vknxworks.SumCtrl" }
}

pub fn test_mode() -> bool {
    if !cfg!(any(test, feature = "testhooks")) {
        return false;
    }
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| crate::hook!("SUMCTRL_TEST").map(|v| !v.is_empty() && v != "0").unwrap_or(false))
}

const HELP: &str = "Usage: sumctrl [--convert | --tools | --calculate [TEXT] [--replace]]

  --convert            open the Convert tab
  --tools              open the Tools tab
  --calculate [TEXT]   work out a sum in a small pop-up, like Calculate in Android's text
                       selection menu: TEXT, or else the copied (or selected) text
  --replace            with --calculate: offer Replace, which prints the answer here (for a
                       script that puts it in place of the selection)
";

fn main() -> glib::ExitCode {
    // The main thread owns the main context from here on: a thread that is ready before run() starts would take it otherwise, and the app
    // wouldn't open.
    let context = gtk::glib::MainContext::default();
    let _main = context.acquire();
    data::guard::harden_process();
    let _ = rt::rt();
    // How the lock's file is, before anything is written.
    data::lock::init();
    // "Forgot PIN?" that was cut off is finished before anything shows.
    if data::reset::pending() {
        rt::rt().block_on(data::reset::run());
    }
    // The app lock's state in the keyring and in the app's files are brought in line, off the start
    // path (it asks the keyring). A lock that was taken off by deleting a file comes back on.
    std::thread::spawn(|| {
        let turned_on = data::lock::reconcile();
        gtk::glib::MainContext::default().invoke(move || ui::lock::settled(turned_on));
    });
    gio::resources_register_include!("sumctrl.gresource").expect("bundled resources");
    let app = adw::Application::builder().application_id(app_id()).flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE).build();
    app.connect_startup(|app| {
        // The phone locks its screen or goes to sleep: SumCtrl locks with it.
        data::guard::on_screen_lock(|| {
            if data::lock::enabled() {
                match ui::window::Window::current() {
                    Some(w) => w.show_lock(),
                    None => data::lock::lock(),
                }
            }
        });
        app::set(app);
        #[cfg(feature = "testhooks")]
        ui::soak::font("SUMCTRL_TEST_FONT");
        events::init();
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::IconTheme::for_display(&display).add_resource_path("/com/vknxworks/SumCtrl/icons");
        }
        let s = data::settings::load();
        theme::init("/com/vknxworks/SumCtrl", &s.theme, s.wallpaper_colour, s.reduce_transparency);
        install_actions(app);
        // The history and the values are read on worker threads (the keyring may take a moment).
        data::history::STORE.load();
        data::values::STORE.load();
    });
    app.connect_shutdown(|_| data::keys::last_try(data::store::seal_now));
    app.connect_command_line(|app, cl| {
        let args: Vec<String> = cl.arguments().iter().skip(1).map(|a| a.to_string_lossy().to_string()).collect();
        let mut pending = vec![];
        let mut calculate: Option<Option<String>> = None;
        let mut replace = false;
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--convert" => pending.push(ui::window::Pending::Tab("convert")),
                "--tools" => pending.push(ui::window::Pending::Tab("tools")),
                "--calculator" => pending.push(ui::window::Pending::Tab("calc")),
                "--replace" => replace = true,
                "--calculate" => {
                    let text = args.get(i + 1).filter(|a| !a.starts_with("--")).cloned();
                    if text.is_some() {
                        i += 1;
                    }
                    calculate = Some(text);
                }
                "--help" | "-h" => {
                    cl.print_literal(HELP);
                    return glib::ExitCode::SUCCESS;
                }
                _ => {}
            }
            i += 1;
        }
        if let Some(text) = calculate {
            ui::calculate::open(app, text, if replace { Some(cl.clone()) } else { None });
            return glib::ExitCode::SUCCESS;
        }
        activate(app, pending);
        glib::ExitCode::SUCCESS
    });
    let args: Vec<String> = std::env::args().collect();
    app.run_with_args(&args)
}

fn activate(app: &adw::Application, pending: Vec<ui::window::Pending>) {
    let w = match ui::window::Window::current() {
        Some(w) => w,
        None => {
            let w = ui::window::Window::new(app);
            w.start();
            w
        }
    };
    // Locked before it's on the screen again, not once it is.
    if data::lock::needs_unlock() {
        w.show_lock();
    }
    w.present();
    for p in pending {
        w.open(p);
    }
}

fn install_actions(app: &adw::Application) {
    let quit = gio::SimpleAction::new("quit", None);
    quit.connect_activate(|_, _| {
        if let Some(a) = app::get() {
            a.quit();
        }
    });
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<Ctrl>q"]);
}
