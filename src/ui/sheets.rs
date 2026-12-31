// SPDX-License-Identifier: GPL-3.0-only
//! The calculator's bottom sheets: History (HistorySheet.kt) and Named values (ValuesSheet.kt).

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::data::dec::Dec;
use crate::data::history::{self, HistoryEntry};
use crate::data::numfmt::NumFmt;
use crate::data::{lock, render, settings, values};
use crate::events::{self, Event};
use crate::i18n::{f, t};
use crate::ui::util;
use crate::ui::widgets::*;
use crate::ui::window::Window;

/// A bottom sheet with a title and buttons on the right, a toast area and scrolling content.
fn sheet_frame(title: &str) -> (adw::Dialog, gtk::Box, gtk::Box, adw::ToastOverlay) {
    let d = adw::Dialog::builder().content_width(520).content_height(640).build();
    let tv = adw::ToolbarView::new();
    let hb = adw::HeaderBar::builder().show_title(false).build();
    let tl = gtk::Label::builder().label(title).css_classes(["title-2"]).margin_start(8).xalign(0.0).wrap(true).natural_wrap_mode(gtk::NaturalWrapMode::None).build();
    // (On two lines when it doesn't fit beside the buttons: "Valeurs nommées" with large text pushed the close button off the screen.)
    hb.pack_start(&crate::ui::title_slot::Slot::around(&tl));
    let actions = hbox(8);
    hb.pack_end(&actions);
    tv.add_top_bar(&hb);
    let body = vbox(0);
    let sc = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&body).build();
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&sc));
    tv.set_content(Some(&toasts));
    d.set_child(Some(&tv));
    (d, body, actions, toasts)
}

fn toast(o: &adw::ToastOverlay, text: &str) {
    let t = adw::Toast::new(&glib::markup_escape_text(text));
    t.set_timeout(4);
    o.add_toast(t);
}

fn small_button(icon_name: &str, tooltip: &str, on: impl Fn() + 'static) -> gtk::Button {
    let b = square_button(icon_name, tooltip, on);
    b.add_css_class("small");
    b
}

// ---------- History ----------

pub fn history_sheet(win: &Window) {
    let (d, body, actions, toasts) = sheet_frame(t("History"));
    let rebuild: Rc<dyn Fn()> = {
        let (w, d2, body, actions, toasts) = (win.clone(), d.clone(), body.clone(), actions.clone(), toasts.clone());
        Rc::new(move || build_history(&w, &d2, &body, &actions, &toasts))
    };
    rebuild();
    {
        let r = rebuild.clone();
        events::on(Event::History, &body, move || r());
    }
    {
        let r = rebuild.clone();
        events::on(Event::Settings, &body, move || r());
    }
    d.present(Some(win.widget()));
}

/// The button for a list that is kept aside because the keyring didn't give its key.
fn try_again(aside: bool) -> Option<(&'static str, Box<dyn Fn()>)> {
    (aside && crate::data::keys::missed()).then(|| (t("Try again"), Box::new(crate::data::keys::try_now) as Box<dyn Fn()>))
}

fn build_history(win: &Window, d: &adw::Dialog, body: &gtk::Box, actions: &gtk::Box, toasts: &adw::ToastOverlay) {
    clear(body);
    clear(actions);
    let entries = history::entries();
    let enabled = settings::load().save_history;
    let fmt = NumFmt::current();
    if !entries.is_empty() {
        let (w, o) = (win.clone(), toasts.clone());
        actions.append(&square_button("sumctrl-download-symbolic", t("Export as CSV"), move || export_csv(&w, &o)));
        let dd = d.clone();
        actions.append(&square_button("sumctrl-delete-sweep-symbolic", t("Clear history"), move || confirm_clear_history(&dd)));
    }
    if entries.is_empty() {
        let body_text = if !enabled {
            t("Turn on Save history in Settings to keep finished sums here.")
        } else if history::STORE.set_aside() {
            t("Your earlier history is stored encrypted on this phone and couldn't be opened, so a new history was started. The earlier one is kept aside, not deleted, and comes back by itself if it can be opened again. Clearing your history deletes it too.")
        } else {
            t("Every sum you finish with = shows up here. Tap one to use its result again, add a note to it, or export them all as a CSV file for a spreadsheet.")
        };
        body.append(&message_view("sumctrl-history-symbolic", if enabled { t("No sums yet") } else { t("History is off") }, Some(body_text), try_again(history::STORE.set_aside())));
        return;
    }
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["background"]).margin_bottom(24).build();
    for e in &entries {
        list.append(&history_row(win, d, e, &fmt));
    }
    // Tap a sum to use its result again.
    let (d2, w) = (d.clone(), win.clone());
    list.connect_row_activated(move |_, r| {
        if let Some(v) = entries.get(r.index() as usize).and_then(|e| Dec::parse(&e.result)) {
            crate::ui::calc::insert(&v);
            d2.close();
            w.select_tab("calc");
        }
    });
    body.append(&list);
}

/// A number is never cut off ("1,2193…" without its "E23" is another number): smaller letters where it's wider than `col`,
/// and a second line, begun between two groups of digits, when they'd be too small.
fn whole_number(l: &gtk::Label, col: &gtk::Box) {
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    let col = col.downgrade();
    crate::ui::fit::when_sized(l, move |l, width| {
        let room = col.upgrade().map_or(0, |c| c.width());
        let plain = l.text().replace('\u{200B}', "");
        l.set_label(&plain);
        if !crate::ui::widgets::word_fits_to(l, if room > 0 { room.min(width) } else { width - 130 }, 0.5) {
            l.set_label(&plain.replace('\u{202F}', "\u{202F}\u{200B}"));
        }
    });
}

fn history_row(_win: &Window, d: &adw::Dialog, e: &HistoryEntry, fmt: &NumFmt) -> gtk::ListBoxRow {
    let row = hbox(4);
    row.add_css_class("sheet-row");
    let col = vbox(2);
    col.set_hexpand(true);
    let sum = gtk::Label::builder().label(format!("{} =", render::tokens(&e.tokens, fmt))).xalign(1.0).justify(gtk::Justification::Right).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).lines(4).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["hist-sum"]).build();
    col.append(&sum);
    let result = Dec::parse(&e.result).map(|v| fmt.result(&v)).unwrap_or_else(|| e.result.clone());
    let result = gtk::Label::builder().label(result).xalign(1.0).justify(gtk::Justification::Right).wrap(true).css_classes(["hist-result"]).build();
    whole_number(&result, &col);
    col.append(&result);
    if let Some(n) = e.note.as_deref().filter(|n| !n.trim().is_empty()) {
        col.append(&gtk::Label::builder().label(n).xalign(1.0).justify(gtk::Justification::Right).wrap(true).lines(3).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["hist-note"]).build());
    }
    col.append(&gtk::Label::builder().label(util::relative(e.time)).xalign(1.0).css_classes(["hist-when"]).build());
    row.append(&col);
    let (id, note) = (e.id, e.note.clone().unwrap_or_default());
    let dd = d.clone();
    row.append(&small_button("sumctrl-edit-note-symbolic", if e.note.as_deref().is_none_or(|n| n.trim().is_empty()) { t("Add a note") } else { t("Change the note") }, move || note_dialog(&dd, id, &note)));
    row.append(&small_button("sumctrl-close-symbolic", t("Remove from history"), move || history::remove(id)));
    gtk::ListBoxRow::builder().child(&row).activatable(true).tooltip_text(t("Use this result")).build()
}

fn confirm_clear_history(parent: &impl IsA<gtk::Widget>) {
    confirm(parent, t("Clear history?"), t("Every saved sum is deleted from this phone. This can't be undone."), t("Clear history"), true, history::clear);
}

/// Asks for the clear-history confirmation from Settings.
pub fn clear_history_from(parent: &impl IsA<gtk::Widget>) {
    confirm_clear_history(parent);
}

/// The whole history as a CSV file you pick (an ordinary file there, not encrypted).
fn export_csv(win: &Window, toasts: &adw::ToastOverlay) {
    lock::expect_return();
    let dlg = gtk::FileDialog::builder().initial_name(format!("sumctrl-history-{}.csv", util::today_iso())).modal(true).build();
    let o = toasts.clone();
    dlg.save(Some(win.widget()), gio::Cancellable::NONE, move |res| {
        let Ok(file) = res else { return };
        let header = [t("Time"), t("Sum"), t("Result"), t("Note")];
        let text = history::csv(&history::entries(), header);
        let ok = file.path().is_some_and(|p| crate::data::save_as::write(&p, text.as_bytes()).is_ok());
        toast(&o, if ok { t("History saved as a CSV file") } else { t("Couldn't save the CSV file") });
    });
}

/// Adds, changes or (left empty) removes the note on a sum.
fn note_dialog(parent: &adw::Dialog, id: i64, initial: &str) {
    let view = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).accepts_tab(false).top_margin(10).bottom_margin(10).left_margin(12).right_margin(12).build();
    view.buffer().set_text(initial);
    // At most 200 characters.
    view.buffer().connect_changed(|b| {
        let text = b.text(&b.start_iter(), &b.end_iter(), false).to_string();
        if text.chars().count() > history::NOTE_MAX {
            let cut: String = text.chars().take(history::NOTE_MAX).collect();
            b.set_text(&cut);
        }
    });
    let frame = gtk::ScrolledWindow::builder().child(&view).min_content_height(88).css_classes(["card"]).hscrollbar_policy(gtk::PolicyType::Never).build();
    let col = vbox(8);
    col.append(&frame);
    col.append(&label(t("What this sum was for. Leave empty to remove the note."), &["dim-label", "caption"]));
    let d = adw::AlertDialog::new(Some(t("Note")), None);
    d.set_extra_child(Some(&col));
    d.add_responses(&[("cancel", t("Cancel")), ("ok", t("Save"))]);
    d.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    d.set_close_response("cancel");
    d.connect_response(None, move |_, r| {
        if r == "ok" {
            let b = view.buffer();
            history::set_note(id, &b.text(&b.start_iter(), &b.end_iter(), false));
        }
    });
    d.present(Some(parent));
}

// ---------- Named values ----------

pub fn values_sheet(win: &Window) {
    let (d, body, actions, _toasts) = sheet_frame(t("Named values"));
    let current = crate::ui::calc::current_value();
    let rebuild: Rc<dyn Fn()> = {
        let (d2, body, actions) = (d.clone(), body.clone(), actions.clone());
        Rc::new(move || build_values(&d2, &body, &actions, current.clone()))
    };
    rebuild();
    for e in [Event::Values, Event::Settings] {
        let r = rebuild.clone();
        events::on(e, &body, move || r());
    }
    d.present(Some(win.widget()));
}

fn build_values(d: &adw::Dialog, body: &gtk::Box, actions: &gtk::Box, current: Option<Dec>) {
    clear(body);
    clear(actions);
    let fmt = NumFmt::current();
    let stored = values::state();
    if let Some(cur) = current.clone() {
        let dd = d.clone();
        actions.append(&square_button("sumctrl-save-symbolic", t("Save the result under a name"), move || name_dialog(&dd, &cur)));
    }
    let mem = hbox(12);
    mem.add_css_class("sheet-row");
    let ml = label(t("Memory"), &[]);
    ml.set_hexpand(true);
    mem.append(&ml);
    let memory = stored.memory.as_deref().and_then(Dec::parse);
    let mv = gtk::Label::builder().label(memory.as_ref().map(|m| fmt.result(m)).unwrap_or_else(|| t("Empty").to_string())).css_classes(["value-number"]).margin_end(8).build();
    if memory.is_none() {
        mv.add_css_class("empty");
    }
    mem.append(&mv);
    body.append(&mem);
    if stored.values.is_empty() {
        body.append(&message_view("sumctrl-data-object-symbolic", t("No named values"), Some(if values::STORE.set_aside() { t("Your earlier named values are stored encrypted on this phone and couldn't be opened, so they were kept aside, not deleted. They come back by themselves if they can be opened again.") } else { t("Save a result under a name, like rate or rent, and use it in later sums with every digit it was saved with. They are kept encrypted on this phone.") }), try_again(values::STORE.set_aside())));
        return;
    }
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["background"]).margin_bottom(24).build();
    for v in stored.values {
        let row = hbox(8);
        row.add_css_class("sheet-row");
        let col = vbox(2);
        col.set_hexpand(true);
        col.append(&gtk::Label::builder().label(&v.name).xalign(0.0).css_classes(["value-name"]).build());
        let shown = Dec::parse(&v.value).map(|x| fmt.result(&x)).unwrap_or_else(|| v.value.clone());
        let shown = gtk::Label::builder().label(shown).xalign(0.0).wrap(true).css_classes(["value-number"]).build();
        whole_number(&shown, &col);
        col.append(&shown);
        row.append(&col);
        let name = v.name.clone();
        row.append(&small_button("sumctrl-close-symbolic", t("Delete this value"), move || values::remove(&name)));
        list.append(&gtk::ListBoxRow::builder().child(&row).activatable(true).tooltip_text(t("Use in the sum")).build());
    }
    let names: Vec<String> = values::state().values.iter().map(|v| v.name.clone()).collect();
    let d2 = d.clone();
    list.connect_row_activated(move |_, r| {
        if let Some(name) = names.get(r.index() as usize) {
            crate::ui::calc::insert_value(name);
            d2.close();
        }
    });
    body.append(&list);
}

/// "Save 1 234 as": a name for the current result.
fn name_dialog(parent: &adw::Dialog, value: &Dec) {
    let fmt = NumFmt::current();
    let e = adw::EntryRow::builder().title(t("Name")).activates_default(true).build();
    crate::ui::hint::fits(&e);
    let lb = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).build();
    lb.append(&e);
    let hint = label(t("Letters, digits and _, starting with a letter. Use it in sums by name."), &["dim-label", "caption"]);
    let col = vbox(8);
    col.append(&lb);
    col.append(&hint);
    let d = adw::AlertDialog::new(Some(&f("Save {value} as", &[("value", &fmt.result(value))])), None);
    d.set_extra_child(Some(&col));
    d.add_responses(&[("cancel", t("Cancel")), ("ok", t("Save"))]);
    d.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("ok"));
    d.set_close_response("cancel");
    d.set_response_enabled("ok", false);
    {
        let d2 = d.clone();
        e.connect_changed(move |e| {
            let text = e.text().to_string();
            if text.chars().count() > values::NAME_MAX {
                e.set_text(&text.chars().take(values::NAME_MAX).collect::<String>());
                return;
            }
            let name = text.trim();
            let valid = values::valid_name(name);
            let exists = values::state().values.iter().any(|v| v.name.to_lowercase() == name.to_lowercase());
            hint.set_label(if !name.is_empty() && !valid {
                t("Start with a letter and use only letters, digits and _. Names of keys such as e, M, Ans or sin can't be used.")
            } else if valid && exists {
                t("A value with this name exists and will be replaced.")
            } else {
                t("Letters, digits and _, starting with a letter. Use it in sums by name.")
            });
            if !name.is_empty() && !valid {
                hint.add_css_class("error");
            } else {
                hint.remove_css_class("error");
            }
            d2.set_response_enabled("ok", valid);
        });
    }
    let v = value.clone();
    let e2 = e.clone();
    d.connect_response(None, move |_, r| {
        let name = e2.text().trim().to_string();
        if r == "ok" && values::valid_name(&name) {
            values::put(&name, &v);
        }
    });
    d.present(Some(parent));
    e.grab_focus();
}
