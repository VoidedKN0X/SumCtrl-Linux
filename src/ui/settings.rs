// SPDX-License-Identifier: GPL-3.0-only
//! Settings (SettingsScreen.kt, BackupSection.kt): the calculator, numbers, export and import,
//! appearance, and privacy and security with the app lock.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::data::backup::{self, BackupError};
use crate::data::{fprint, lock};
use crate::data::numfmt::{currency_label, CURRENCIES};
use crate::data::settings::{self, DecimalSeparator, LOCK_TIMEOUTS};
use crate::events::{self, Event};
use crate::i18n::{f, plural, t};
use crate::rt;
use crate::ui::widgets::*;
use crate::ui::window::Window;

pub fn sub_page(title: &str, tag: &str, child: &impl IsA<gtk::Widget>) -> adw::NavigationPage {
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&BackBar::new(title, None, None).hb);
    tv.set_content(Some(child));
    adw::NavigationPage::builder().title(title).tag(tag).child(&tv).build()
}

pub fn page(win: &Window) -> adw::NavigationPage {
    let col = column();
    build(win, &col);
    let page = sub_page(t("Settings"), "settings", &scrolled(&col));
    // Rebuilt when coming back from a PIN screen, and when the settings or the history change.
    let (w, c) = (win.clone(), col.clone());
    page.connect_showing(move |_| {
        clear(&c);
        build(&w, &c);
    });
    for e in [Event::Settings, Event::History] {
        let (w, c) = (win.clone(), col.clone());
        events::on(e, &col, move || {
            let scroll = c.ancestor(gtk::ScrolledWindow::static_type()).and_then(|s| s.downcast::<gtk::ScrolledWindow>().ok()).map(|s| s.vadjustment().value());
            clear(&c);
            build(&w, &c);
            if let Some(v) = scroll {
                let c2 = c.clone();
                glib::idle_add_local_once(move || {
                    if let Some(s) = c2.ancestor(gtk::ScrolledWindow::static_type()).and_then(|s| s.downcast::<gtk::ScrolledWindow>().ok()) {
                        s.vadjustment().set_value(v);
                    }
                });
            }
        });
    }
    page
}

/// A row that shows its current choice and picks another in a bottom sheet (GroupChoice).
fn choice<T: Clone + PartialEq + 'static>(win: &Window, title: &str, icon_name: &str, options: Vec<(T, String)>, selected: T, fallback: Option<String>, on: impl Fn(T) + 'static) -> adw::ActionRow {
    let current = options.iter().find(|(v, _)| *v == selected).map(|(_, n)| n.clone()).or(fallback).unwrap_or_default();
    let (w, title2) = (win.clone(), title.to_string());
    let on = Rc::new(on);
    nav_row(title, Some(&current), Some(icon_name), move || {
        let on = on.clone();
        choice_sheet(w.widget(), &title2, options.clone(), Some(selected.clone()), move |v| on(v));
    })
}

fn set(f: impl FnOnce(&mut settings::Settings)) {
    settings::update(f);
    events::emit(Event::Settings);
}

pub fn theme_name(k: &str) -> &'static str {
    match k {
        "light" => t("Light"),
        "dark" => t("Dark"),
        "black" => t("Pure black"),
        _ => t("Follow system"),
    }
}

pub fn lock_timeout_label(s: i64) -> &'static str {
    match s {
        0 => t("As soon as you leave the app"),
        60 => t("After 1 minute away"),
        300 => t("After 5 minutes away"),
        900 => t("After 15 minutes away"),
        3600 => t("After 1 hour away"),
        _ => t("Only when the app restarts"),
    }
}

fn separator_label(d: DecimalSeparator) -> &'static str {
    match d {
        DecimalSeparator::Phone => t("Follow the phone"),
        DecimalSeparator::Comma => t("Comma (1,5)"),
        DecimalSeparator::Point => t("Point (1.5)"),
    }
}

fn build(win: &Window, col: &gtk::Box) {
    let s = settings::load();

    // History, key vibration and the angle unit.
    let g = group(Some(t("Calculator")), Some(t("History is stored only on this phone and never leaves it.")));
    g.add(&switch_row(t("Save history"), Some(t("Keep finished sums so you can reuse them")), Some("sumctrl-history-symbolic"), s.save_history, |on| set(|s| s.save_history = on)));
    let n = crate::data::history::entries().len() as i64;
    let clear_row = row(t("Clear history"), Some(&plural(n, "{n} sum saved on this phone", "{n} sums saved on this phone", &[])), Some("sumctrl-delete-sweep-symbolic"));
    if n > 0 {
        clear_row.set_activatable(true);
        let w = win.clone();
        clear_row.connect_activated(move |_| crate::ui::sheets::clear_history_from(w.widget()));
    }
    g.add(&clear_row);
    g.add(&switch_row(t("Vibrate on key press"), Some(t("A short tick on every key")), Some("sumctrl-vibration-symbolic"), s.key_haptics, |on| set(|s| s.key_haptics = on)));
    g.add(&choice(win, t("Angles"), "sumctrl-angle-symbolic", vec![(true, t("Degrees").to_string()), (false, t("Radians").to_string())], s.degrees, None, |d| set(|s| s.degrees = d)));
    col.append(&g);

    // How numbers look, and the money settings for the work tools.
    let g = group(Some(t("Numbers")), Some(t("Typing accepts both a comma and a point, whatever is shown. The currency labels amounts in the work tools; money is only converted in the Currency tool, with a rate you type.")));
    g.add(&choice(win, t("Decimal separator"), "sumctrl-straighten-symbolic", DecimalSeparator::ALL.iter().map(|d| (*d, separator_label(*d).to_string())).collect(), s.decimal_separator, None, |d| set(|s| s.decimal_separator = d)));
    g.add(&switch_row(t("Group thousands"), Some(t("Show 1 234 567 instead of 1234567")), Some("sumctrl-list-numbered-symbolic"), s.group_thousands, |on| set(|s| s.group_thousands = on)));
    g.add(&choice(win, t("Currency"), "sumctrl-payments-symbolic", CURRENCIES.iter().map(|c| (c.to_string(), currency_label(c))).collect(), s.currency.clone(), Some(s.currency.clone()), |c| set(|s| s.currency = c.clone())));
    g.add(&choice(win, t("VAT rate to start with"), "sumctrl-percent-symbolic", ["21", "12", "6", "0", "20", "19", "10", "5"].iter().map(|r| (r.to_string(), format!("{r}\u{a0}%"))).collect(), s.vat_rate.clone(), Some(format!("{}\u{a0}%", s.vat_rate)), |r| set(|s| s.vat_rate = r.clone())));
    col.append(&g);

    backup_group(win, col);

    let g = group(Some(t("Appearance")), None);
    g.add(&choice(win, t("Theme"), "weather-clear-night-symbolic", crate::theme::CHOICES.iter().map(|(k, _)| (k.to_string(), theme_name(k).to_string())).collect(), s.theme.clone(), None, |c| {
        set(|s| s.theme = c.clone());
        crate::theme::apply(&c);
    }));
    g.add(&switch_row(t("Colour from wallpaper"), Some(t("Use your wallpaper's colour as the accent instead of this app's own")), Some("preferences-color-symbolic"), s.wallpaper_colour, |on| {
        let s = settings::update(|s| s.wallpaper_colour = on);
        crate::theme::set_options(s.wallpaper_colour, s.reduce_transparency);
        events::emit(Event::Settings);
    }));
    g.add(&switch_row(t("Reduce transparency"), Some(t("Solid panels instead of glass, nothing blurred")), Some("view-restore-symbolic"), s.reduce_transparency, |on| {
        let s = settings::update(|s| s.reduce_transparency = on);
        crate::theme::set_options(s.wallpaper_colour, s.reduce_transparency);
    }));
    col.append(&g);

    privacy_group(win, col, &s);
}

fn backup_group(win: &Window, col: &gtk::Box) {
    let g = group(Some(t("Export and import")), Some(t("A settings file holds how the calculator and numbers look and the work tools' starting values. It never holds your history, memory, named values, the app lock or its PIN.")));
    {
        let w = win.clone();
        g.add(&action_row(t("Export settings"), Some(t("Save them to a file you pick")), Some("sumctrl-download-symbolic"), move || {
            lock::expect_return();
            let d = gtk::FileDialog::builder().initial_name(format!("sumctrl-settings-{}.json", crate::ui::util::today_iso())).modal(true).build();
            let w2 = w.clone();
            d.save(Some(w.widget()), gio::Cancellable::NONE, move |res| {
                let Ok(file) = res else { return };
                let now = glib::DateTime::now_local().ok().and_then(|d| d.format_iso8601().ok()).map(|s| s.to_string()).unwrap_or_default();
                let text = backup::export(&settings::load(), &now);
                let ok = file.path().is_some_and(|p| crate::data::save_as::write(&p, text.as_bytes()).is_ok());
                w2.toast(if ok { t("Settings saved to the file") } else { t("Couldn't save the file") });
            });
        }));
    }
    {
        let w = win.clone();
        g.add(&action_row(t("Import settings"), Some(t("From a SumCtrl settings file")), Some("sumctrl-upload-symbolic"), move || {
            lock::expect_return();
            let d = gtk::FileDialog::builder().modal(true).build();
            let w2 = w.clone();
            d.open(Some(w.widget()), gio::Cancellable::NONE, move |res| {
                let Ok(file) = res else { return };
                let Some(p) = file.path() else { return };
                let bytes = match std::fs::metadata(&p) {
                    Ok(m) if m.len() as usize > backup::MAX_BYTES => None,
                    Ok(_) => std::fs::read(&p).ok(),
                    Err(_) => None,
                };
                let Some(bytes) = bytes else {
                    w2.toast(t("This isn't a SumCtrl settings file, or it's damaged."));
                    return;
                };
                match backup::parse(&String::from_utf8_lossy(&bytes)) {
                    Err(BackupError::TooNew) => w2.toast(t("This file is from a newer SumCtrl. Update SumCtrl first.")),
                    Err(BackupError::NotValid) => w2.toast(t("This isn't a SumCtrl settings file, or it's damaged.")),
                    Ok(b) => import_question(&w2, b),
                }
            });
        }));
    }
    col.append(&g);
}

fn import_question(win: &Window, b: backup::Backup) {
    let when: String = b.created_at.clone().unwrap_or_else(|| "?".into()).chars().take(10).collect();
    let w = win.clone();
    confirm(win.widget(), t("Import settings?"), &f("The settings from the file of {date} replace these settings here: angles, scientific keys, key vibration, save history, decimal separator, thousands grouping, currency, the VAT rate to start with and the currency tool's currencies and rate. The app lock, history, memory and named values stay as they are.", &[("date", &when)]), t("Import"), false, move || {
        // Applied to the settings as they are now, so a change made meanwhile isn't lost.
        settings::update(|s| *s = backup::apply(&b, s));
        events::emit(Event::Settings);
        w.toast(t("Settings imported"));
    });
}

fn privacy_group(win: &Window, col: &gtk::Box, s: &settings::Settings) {
    let g = group(Some(t("Privacy and security")), Some(t("SumCtrl works fully offline: it has no internet permission, analytics or tracking. Everything stays on this phone. The app lock keeps SumCtrl closed to anyone without your PIN.")));
    let w = win.clone();
    let sw = switch_row(t("App lock"), Some(t("Ask for an app PIN (and optionally your fingerprint) when opening SumCtrl, so nobody else can see your history")), Some("system-lock-screen-symbolic"), lock::enabled(), move |on| {
        if on == lock::enabled() {
            return;
        }
        if on {
            crate::ui::lock::enable(&w);
        } else {
            crate::ui::lock::disable(&w);
        }
    });
    // Back on Settings without finishing the PIN page: the switch shows the real state.
    sw.connect_map(|r| r.set_active(lock::enabled()));
    g.add(&sw);
    if lock::enabled() {
        let w = win.clone();
        g.add(&nav_row(t("Change app PIN"), Some(&f("At least {n} digits, separate from your phone's PIN", &[("n", &lock::PIN_MIN)])), Some("dialog-password-symbolic"), move || crate::ui::lock::change(&w)));
        let fp_on = lock::fingerprint_enabled();
        let fp = switch_row(t("Unlock with fingerprint"), Some(t("Only strong biometrics such as your fingerprint, checked by the phone's secure hardware. The PIN is still needed after a restart and every 72 hours.")), Some("auth-fingerprint-symbolic"), fp_on, {
            let w = win.clone();
            move |on| {
                if on == lock::fingerprint_enabled() {
                    return;
                }
                if !on {
                    rt::spawn_local(async { rt::run(lock::disable_fingerprint()).await });
                    return;
                }
                let w2 = w.clone();
                crate::ui::lock::before_fingerprint(&w, std::rc::Rc::new(move |at| {
                    if lock::locks() != at {
                        return;
                    }
                    // Confirm your fingerprint once before it can unlock.
                    let w = w2.clone();
                    w.toast(t("Touch the fingerprint sensor"));
                    rt::spawn_local(async move {
                        let front = w.widget().clone();
                        let stays = crate::ui::lock::page_stays(&w);
                        let matched = fprint::ask(None, || lock::locks() == at && front.is_active() && stays()).await == fprint::Answer::Match;
                        let fingers = if matched { fprint::fingers().await } else { None };
                        let ok = lock::locks() == at && rt::run(lock::enable_fingerprint(fingers)).await;
                        if lock::locks() != at {
                            return;
                        }
                        if !ok {
                            w.toast(t("Couldn't set up fingerprint unlock"));
                        }
                        events::emit(Event::Settings);
                    });
                }));
            }
        });
        // Left without the PIN: the switch shows the real state again.
        fp.connect_map(|r| r.set_active(lock::fingerprint_enabled()));
        if !fp_on {
            let fp2 = fp.clone();
            fp.set_sensitive(false);
            rt::spawn_local(async move {
                let have = fprint::available().await;
                fp2.set_sensitive(have);
                if !have {
                    fp2.set_subtitle(t("Set up a fingerprint on this phone first"));
                }
            });
        }
        g.add(&fp);
        g.add(&choice(win, t("Lock again"), "alarm-symbolic", LOCK_TIMEOUTS.iter().map(|s| (*s, lock_timeout_label(*s).to_string())).collect(), s.lock_timeout, None, |v| set(|s| s.lock_timeout = v)));
    }
    col.append(&g);
}
