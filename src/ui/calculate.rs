// SPDX-License-Identifier: GPL-3.0-only
//! "Calculate" (CalculateActivity.kt): a small pop-up that works out a sum from text, like
//! Android's Calculate in the text-selection menu of other apps. Phosh has no such menu, so the
//! text comes from the command line (`sumctrl --calculate "12,50 + 3,20"`), or else from what was
//! copied (or selected) in another app. It shows nothing from behind the app lock and saves nothing.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::data::dec::Dec;
use crate::data::engine::{self as en, CalcError};
use crate::data::numfmt::{phone_decimal, NumFmt};
use crate::data::{render, textexpr};
use crate::i18n::t;
use crate::ui::widgets::*;

/// Opens the pop-up. [cl] is the calling command line for `--replace` (the answer is printed there).
pub fn open(app: &adw::Application, text: Option<String>, cl: Option<gio::ApplicationCommandLine>) {
    let body = vbox(8);
    body.add_css_class("calc-popup");
    let win = adw::Window::builder().application(app).title(t("Calculate")).default_width(420).modal(false).content(&body).build();
    win.set_resizable(false);
    body.append(&gtk::Label::builder().label("SumCtrl").xalign(0.0).css_classes(["title-2"]).build());
    let content = vbox(8);
    body.append(&content);
    let buttons = hbox(8);
    buttons.set_halign(gtk::Align::End);
    body.append(&buttons);
    let cl = Rc::new(RefCell::new(cl));
    {
        let cl = cl.clone();
        win.connect_close_request(move |_| {
            // The calling command finishes when this goes.
            cl.replace(None);
            glib::Propagation::Proceed
        });
    }
    let show = {
        let (win, content, buttons, cl) = (win.clone(), content.clone(), buttons.clone(), cl.clone());
        move |text: String| fill(&win, &content, &buttons, &text, cl.clone())
    };
    match text {
        Some(t) => {
            show(t);
            win.present();
        }
        None => {
            // Wayland gives the clipboard to the window in front: read it once the pop-up has the focus.
            win.present();
            let done = Rc::new(std::cell::Cell::new(false));
            let show = Rc::new(show);
            let read = {
                let (done, show) = (done.clone(), show.clone());
                move |w: &adw::Window| {
                    if done.replace(true) {
                        return;
                    }
                    let show = show.clone();
                    let display = WidgetExt::display(w);
                    let primary = display.primary_clipboard();
                    display.clipboard().read_text_async(gio::Cancellable::NONE, move |r| {
                        let copied = r.ok().flatten().map(|s| s.to_string()).unwrap_or_default();
                        if textexpr::parse(&copied).is_some() {
                            show(copied);
                            return;
                        }
                        // The selected text, when what was copied isn't a sum.
                        primary.read_text_async(gio::Cancellable::NONE, move |r| {
                            let selected = r.ok().flatten().map(|s| s.to_string()).unwrap_or_default();
                            show(if textexpr::parse(&selected).is_some() { selected } else { copied });
                        });
                    });
                }
            };
            if win.is_active() {
                read(&win);
            } else {
                win.connect_is_active_notify(move |w| {
                    if w.is_active() {
                        read(w);
                    }
                });
            }
        }
    }
}

fn fill(win: &adw::Window, content: &gtk::Box, buttons: &gtk::Box, text: &str, cl: Rc<RefCell<Option<gio::ApplicationCommandLine>>>) {
    clear(content);
    clear(buttons);
    let fmt = NumFmt::current();
    let tokens = textexpr::parse(text);
    let outcome: Option<Result<Dec, CalcError>> = tokens.as_ref().map(|tk| en::evaluate(tk, true, &Dec::zero(), &Default::default()));
    // The answer goes back with the decimal separator the text used, or the phone's.
    let decimal = textexpr::decimal_of(text).unwrap_or_else(phone_decimal);
    match (&tokens, &outcome) {
        (None, _) | (_, None) => {
            content.append(&label(t("The selected text isn't a sum SumCtrl can read. Select numbers with +, −, ×, ÷, %, ^ or brackets, like 12,50 + 3,20."), &["dim-label"]));
        }
        (Some(tk), Some(res)) => {
            content.append(&gtk::Label::builder().label(format!("{} =", render::tokens(tk, &fmt))).xalign(1.0).justify(gtk::Justification::Right).wrap(true).wrap_mode(gtk::pango::WrapMode::Char).lines(3).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["hist-sum"]).build());
            let (shown, ok) = match res {
                Ok(v) => (fmt.result(v), true),
                Err(e) => (crate::ui::calc::error_text(*e).to_string(), false),
            };
            let l = gtk::Label::builder().label(shown).xalign(1.0).wrap(true).wrap_mode(gtk::pango::WrapMode::Char).lines(2).css_classes(["readout", "s34"]).build();
            if !ok {
                l.add_css_class("error");
            }
            content.append(&l);
        }
    }
    let w = win.clone();
    buttons.append(&flat(t("Close"), move |_| w.close()));
    // For checking on a device: SUMCTRL_AUTO=copy or =replace presses that button after 2 seconds.
    let auto = std::env::var("SUMCTRL_AUTO").ok();
    if let Some(Ok(v)) = &outcome {
        let answer = textexpr::answer(v, decimal);
        let (w, a) = (win.clone(), answer.clone());
        let copy_button = flat(t("Copy"), move |_| {
            copy(&a);
            // The clipboard stays with the app a moment longer, so the copy isn't lost when the pop-up closes.
            let w = w.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || w.close());
        });
        buttons.append(&copy_button);
        if auto.as_deref() == Some("copy") {
            unsafe { std::env::remove_var("SUMCTRL_AUTO") };
            glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || copy_button.emit_clicked());
        }
        if cl.borrow().is_some() {
            let (w, a, cl) = (win.clone(), answer, cl.clone());
            let replace = flat(t("Replace"), move |_| {
                if let Some(c) = cl.borrow().as_ref() {
                    c.print_literal(&format!("{a}\n"));
                }
                w.close();
            });
            buttons.append(&replace);
            if auto.as_deref() == Some("replace") {
                glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || replace.emit_clicked());
            }
        }
    }
}
