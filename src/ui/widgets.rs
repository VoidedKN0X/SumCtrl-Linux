// SPDX-License-Identifier: GPL-3.0-only
//! The Ctrl building blocks (Ctrl.kt, Ui.kt): grouped rows, switches, choices, cards, chips,
//! dialogs and bottom sheets, on libadwaita.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::i18n::t;

pub fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::builder().label(text).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).xalign(0.0).build();
    for c in classes {
        l.add_css_class(c);
    }
    l
}

pub fn vbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

pub fn hbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, spacing)
}

/// A page's scrolling column, clamped to a readable width, with room for the tab bar.
pub fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let clamp = adw::Clamp::builder().maximum_size(640).child(child).build();
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&clamp).build()
}

pub fn column() -> gtk::Box {
    let b = vbox(12);
    // Android's 20 gutter on both sides.
    b.set_margin_start(20);
    b.set_margin_end(20);
    b.set_margin_top(8);
    b.set_margin_bottom(24);
    b
}

pub fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
        // Rebuilt content goes for good once it isn't put back (its closures hold it, release.rs).
        crate::ui::release::removed(&c);
    }
}

/// A long heading goes over two lines (GTK's own cuts it off with "…").
fn wrap_title(w: &gtk::Widget) {
    let mut c = w.first_child();
    while let Some(ch) = c {
        match ch.downcast_ref::<gtk::Label>() {
            Some(l) if l.has_css_class("heading") => {
                l.set_ellipsize(gtk::pango::EllipsizeMode::None);
                l.set_wrap(true);
                l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            }
            Some(_) => {}
            None => wrap_title(&ch),
        }
        c = ch.next_sibling();
    }
}

pub fn group(title: Option<&str>, footer: Option<&str>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::new();
    if let Some(t) = title {
        // SectionLabel: mono, upper case, in the muted tone.
        g.set_title(&glib::markup_escape_text(&t.to_uppercase()));
        wrap_title(g.upcast_ref());
    }
    g.add_css_class("ctrl-group");
    if let Some(f) = footer {
        let l = label(f, &["dim-label", "caption"]);
        l.set_margin_top(8);
        l.set_margin_start(6);
        l.set_margin_end(6);
        g.add(&l);
    }
    g
}

/// A row's icon in its small rounded tile (GroupRow: 36, corners 12, the raised tone).
pub fn row_tile(name: &str) -> gtk::Image {
    let i = gtk::Image::from_icon_name(name);
    i.add_css_class("row-tile");
    i.set_valign(gtk::Align::Center);
    i
}

fn row_icon(row: &adw::ActionRow, name: Option<&str>, class: Option<&str>) {
    if let Some(n) = name {
        let i = row_tile(n);
        if let Some(c) = class {
            i.add_css_class(c);
        }
        row.add_prefix(&i);
    }
}

/// A row: title, subtitle, optional icon; [on] makes it tappable (with a chevron when [chevron]).
pub fn row(title: &str, subtitle: Option<&str>, icon_name: Option<&str>) -> adw::ActionRow {
    let r = adw::ActionRow::builder().title(glib::markup_escape_text(title)).use_markup(true).build();
    r.set_title_lines(0);
    if let Some(s) = subtitle.filter(|s| !s.is_empty()) {
        r.set_subtitle(&glib::markup_escape_text(s));
        r.set_subtitle_lines(0);
    }
    row_icon(&r, icon_name, None);
    r
}

pub fn nav_row(title: &str, subtitle: Option<&str>, icon_name: Option<&str>, on: impl Fn() + 'static) -> adw::ActionRow {
    let r = row(title, subtitle, icon_name);
    r.set_activatable(true);
    r.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    r.connect_activated(move |_| on());
    r
}

pub fn action_row(title: &str, subtitle: Option<&str>, icon_name: Option<&str>, on: impl Fn() + 'static) -> adw::ActionRow {
    let r = row(title, subtitle, icon_name);
    r.set_activatable(true);
    r.connect_activated(move |_| on());
    r
}

/// A switch row that only calls [on] when the user flips it (not when set from code).
pub fn switch_row(title: &str, subtitle: Option<&str>, icon_name: Option<&str>, active: bool, on: impl Fn(bool) + 'static) -> adw::SwitchRow {
    let r = adw::SwitchRow::builder().title(glib::markup_escape_text(title)).active(active).build();
    r.set_title_lines(0);
    if let Some(s) = subtitle.filter(|s| !s.is_empty()) {
        r.set_subtitle(&glib::markup_escape_text(s));
        r.set_subtitle_lines(0);
    }
    if let Some(n) = icon_name {
        r.add_prefix(&row_tile(n));
    }
    r.connect_active_notify(move |r| {
        if r.widget_name() != "quiet" {
            // A light tick when flipped, like the system switches (islandToggle).
            crate::app::haptic(if r.is_active() { crate::haptic::ON } else { crate::haptic::OFF });
            on(r.is_active());
        }
    });
    r
}

/// The phone's text size is about 1.4 times the usual one, or larger.
pub fn large_text() -> bool {
    gtk::Settings::default().is_some_and(|s| s.gtk_xft_dpi() > 135_000)
}

/// Smaller letters when the widest word of `l` is wider than `room`.
pub fn word_fits(l: &gtk::Label, room: i32) {
    word_fits_to(l, room, 0.65);
}

/// [word_fits], down to `least` times the usual size. False: it's still wider than that.
pub fn word_fits_to(l: &gtk::Label, room: i32, least: f64) -> bool {
    l.set_attributes(None);
    l.set_wrap_mode(gtk::pango::WrapMode::Word);
    let mut scale = 1.0;
    for _ in 0..3 {
        let word = l.measure(gtk::Orientation::Horizontal, -1).0;
        if word <= room || room <= 0 {
            break;
        }
        scale = f64::max(scale * room as f64 / word as f64 * 0.98, least);
        let small = gtk::pango::AttrList::new();
        small.insert(gtk::pango::AttrFloat::new_scale(scale));
        l.set_attributes(Some(&small));
    }
    let fits = room <= 0 || l.measure(gtk::Orientation::Horizontal, -1).0 <= room;
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    fits
}

/// The name in the tab bar's pill: smaller letters when the bar, with the icons beside it, would be wider than the window.
pub fn tab_fits(bar: &gtk::Box, name: &gtk::Label) {
    let bar = bar.downgrade();
    crate::ui::fit::when_sized(name, move |l, width| {
        let Some(bar) = bar.upgrade() else { return };
        l.set_attributes(None);
        l.set_ellipsize(gtk::pango::EllipsizeMode::None);
        let wide = |w: &gtk::Widget| w.measure(gtk::Orientation::Horizontal, -1).0;
        word_fits(l, width - 52 - (wide(bar.upcast_ref()) - wide(l.upcast_ref())));
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    });
}

/// Up to three lines at large text, two else, then "…". A word that alone is wider than the room gets smaller letters first,
/// and breaks only when they'd be too small.
fn fit_title(l: &gtk::Label, room: i32) {
    use gtk::pango::{AttrFloat, AttrList, EllipsizeMode, WrapMode};
    l.set_attributes(None);
    if room <= 0 {
        return;
    }
    l.set_lines(if gtk::Settings::default().is_some_and(|s| s.gtk_xft_dpi() > 98304) { 3 } else { 2 });
    l.set_ellipsize(EllipsizeMode::None);
    l.set_wrap_mode(WrapMode::Word);
    let mut scale = 1.0;
    for _ in 0..3 {
        let word = l.measure(gtk::Orientation::Horizontal, -1).0;
        if word <= room {
            break;
        }
        scale = f64::max(scale * room as f64 / word as f64 * 0.98, 0.65);
        let small = AttrList::new();
        small.insert(AttrFloat::new_scale(scale));
        l.set_attributes(Some(&small));
    }
    l.set_wrap_mode(WrapMode::WordChar);
    l.set_ellipsize(EllipsizeMode::End);
}

/// The title of a top bar keeps to the room that the bar's buttons leave ([fit_title]).
fn title_fits(title: &gtk::Label, bar: &adw::HeaderBar) {
    // (The bar's own padding, and the gaps between what stands in it.)
    fn beside(l: &gtk::Label, bar: &adw::HeaderBar) -> i32 {
        fn walk(w: &gtk::Widget, title: &gtk::Widget) -> i32 {
            if w == title || !w.is_visible() {
                return 0;
            }
            if w.is::<gtk::Button>() || w.is::<gtk::MenuButton>() {
                return w.measure(gtk::Orientation::Horizontal, -1).1 + 7;
            }
            let (mut sum, mut c) = (0, w.first_child());
            while let Some(x) = c {
                sum += walk(&x, title);
                c = x.next_sibling();
            }
            sum
        }
        walk(bar.upcast_ref(), l.upcast_ref()) + 52
    }
    let b = bar.downgrade();
    let again = move |l: &gtk::Label, width: i32| {
        if let Some(b) = b.upgrade().filter(|_| width > 0) {
            fit_title(l, width - beside(l, &b));
        }
    };
    let b2 = again.clone();
    crate::ui::fit::when_sized(title, move |l, width| again(l, width));
    title.connect_label_notify(move |l| {
        if l.is_mapped() {
            b2(l, l.root().map_or(0, |r| r.width()));
        }
    });
}

/// A sub screen's top bar (ScreenTopBar): a 44 square back button with a thin edge, then the title
/// on the left with an optional mono subtitle under it, and actions on the right (pack_end).
#[derive(Clone)]
pub struct BackBar {
    pub hb: adw::HeaderBar,
    title: gtk::Label,
    pub subtitle: gtk::Label,
}

impl BackBar {
    /// [on_back]: None goes back a page (navigation.pop).
    pub fn new(title: &str, subtitle: Option<&str>, on_back: Option<Box<dyn Fn()>>) -> BackBar {
        Self::with_icon(title, subtitle, "go-previous-symbolic", t("Back"), on_back)
    }

    pub fn with_icon(title: &str, subtitle: Option<&str>, icon_name: &str, tooltip: &str, on_back: Option<Box<dyn Fn()>>) -> BackBar {
        let hb = adw::HeaderBar::builder().show_back_button(false).show_start_title_buttons(false).show_end_title_buttons(false).css_classes(["ctrl-backbar"]).build();
        hb.set_title_widget(Some(&gtk::Box::new(gtk::Orientation::Horizontal, 0)));
        let back = gtk::Button::builder().icon_name(icon_name).tooltip_text(tooltip).css_classes(["square-button"]).valign(gtk::Align::Center).build();
        match on_back {
            Some(f) => {
                back.connect_clicked(move |_| f());
            }
            None => back.set_action_name(Some("navigation.pop")),
        }
        hb.pack_start(&back);
        // A title that doesn't fit beside the buttons goes on in a second line (with large text a third) instead of being cut off.
        let lines = if gtk::Settings::default().is_some_and(|s| s.gtk_xft_dpi() > 98304) { 3 } else { 2 };
        let tl = gtk::Label::builder().label(title).xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).natural_wrap_mode(gtk::NaturalWrapMode::None).lines(lines).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["back-title"]).build();
        let sl = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["back-sub"]).build();
        let tb = vbox(0);
        tb.set_valign(gtk::Align::Center);
        tb.append(&tl);
        tb.append(&sl);
        hb.pack_start(&super::title_slot::Slot::around(&tb));
        title_fits(&tl, &hb);
        let me = BackBar { hb, title: tl, subtitle: sl };
        me.set_title(title);
        me.set_subtitle(subtitle.unwrap_or(""));
        me
    }

    pub fn set_title(&self, text: &str) {
        self.title.set_label(text);
        self.title.set_visible(!text.is_empty());
    }

    pub fn set_subtitle(&self, text: &str) {
        self.subtitle.set_label(text);
        self.subtitle.set_visible(!text.is_empty());
    }

    pub fn pack_end(&self, w: &impl IsA<gtk::Widget>) {
        self.hb.pack_end(w);
    }
}

pub fn flat(text: &str, on: impl Fn(&gtk::Button) + 'static) -> gtk::Button {
    let b = gtk::Button::builder().label(text).css_classes(["flat"]).build();
    b.connect_clicked(on);
    b
}

/// The buttons of a question show their whole text, on two lines when it's long in large text.
fn whole_buttons(w: &gtk::Widget) {
    if let Some(l) = w.downcast_ref::<gtk::Button>().and_then(|b| b.child()).and_downcast::<gtk::Label>() {
        l.set_ellipsize(gtk::pango::EllipsizeMode::None);
        l.set_wrap(true);
        l.set_justify(gtk::Justification::Center);
        // (The dialog counts with one line: the room for a second one is asked for when its width is known.)
        l.add_tick_callback(|l, _| {
            if l.width() == 0 {
                return gtk::glib::ControlFlow::Continue;
            }
            l.set_height_request(l.measure(gtk::Orientation::Vertical, l.width()).1);
            gtk::glib::ControlFlow::Break
        });
        return;
    }
    let mut c = w.first_child();
    while let Some(ch) = c {
        whole_buttons(&ch);
        c = ch.next_sibling();
    }
}

/// A confirmation dialog (ConfirmDialog in Ui.kt).
pub fn confirm(parent: &impl IsA<gtk::Widget>, title: &str, body: &str, confirm_label: &str, danger: bool, on: impl Fn() + 'static) {
    let d = adw::AlertDialog::new(Some(title), Some(body));
    d.add_responses(&[("cancel", t("Cancel")), ("ok", confirm_label)]);
    d.connect_map(|d| whole_buttons(d.upcast_ref()));
    d.set_response_appearance("ok", if danger { adw::ResponseAppearance::Destructive } else { adw::ResponseAppearance::Suggested });
    d.set_default_response(Some("cancel"));
    d.connect_response(None, move |_, r| {
        if r == "ok" {
            on();
        }
    });
    d.present(Some(parent));
    auto_respond(&d);
}

/// Opens a link in the browser (doesn't count as leaving for the app lock).
pub fn open_uri(parent: &impl IsA<gtk::Window>, uri: &str) {
    crate::data::lock::expect_return();
    gtk::UriLauncher::new(uri).launch(Some(parent), gtk::gio::Cancellable::NONE, |_| {});
}

pub fn copy(text: &str) {
    let Some(d) = gtk::gdk::Display::default() else { return };
    let cb = d.clipboard();
    cb.set_text(text);
    // On Wayland the copied text lives in the app that copied it: SumCtrl keeps running (without a
    // window) until something else is copied, at most 30 minutes, so the copy outlives the pop-up.
    let Some(app) = crate::app::get() else { return };
    let guard = Rc::new(std::cell::RefCell::new(Some(app.hold())));
    let handler: Rc<std::cell::RefCell<Option<glib::SignalHandlerId>>> = Rc::new(std::cell::RefCell::new(None));
    let (g2, h2) = (guard.clone(), handler.clone());
    let id = cb.connect_changed(move |cb| {
        if !cb.is_local() {
            g2.replace(None);
            if let Some(id) = h2.borrow_mut().take() {
                cb.disconnect(id);
            }
        }
    });
    handler.replace(Some(id));
    glib::timeout_add_local_once(std::time::Duration::from_secs(30 * 60), move || {
        guard.replace(None);
    });
}

/// For checking flows on a device: SUMCTRL_AUTO=ok answers the next dialog with "ok" after 3 seconds.
pub fn auto_respond(d: &adw::AlertDialog) {
    if crate::hook!("SUMCTRL_AUTO").as_deref() != Ok("ok") {
        return;
    }
    unsafe { std::env::remove_var("SUMCTRL_AUTO") };
    let d = d.clone();
    glib::timeout_add_local_once(std::time::Duration::from_secs(3), move || {
        d.emit_by_name::<()>("response", &[&"ok"]);
        d.close();
    });
}

// ---------- SumCtrl additions ----------

/// A big message in the middle of a page (MessageView): an icon tile, a title, a body and an
/// optional button.
pub fn message_view(icon_name: &str, title: &str, body: Option<&str>, action: Option<(&str, Box<dyn Fn()>)>) -> gtk::Box {
    let b = vbox(12);
    b.set_valign(gtk::Align::Center);
    b.set_halign(gtk::Align::Center);
    b.set_vexpand(true);
    b.set_margin_top(32);
    b.set_margin_bottom(32);
    b.set_margin_start(32);
    b.set_margin_end(32);
    let tile = gtk::Box::builder().css_classes(["message-tile"]).halign(gtk::Align::Center).build();
    let i = icon(icon_name, 30, &["dim-label"]);
    i.set_hexpand(true);
    tile.append(&i);
    b.append(&tile);
    let tl = gtk::Label::builder().label(title).wrap(true).justify(gtk::Justification::Center).max_width_chars(28).css_classes(["title-3"]).build();
    tl.set_margin_top(4);
    b.append(&tl);
    if let Some(body) = body {
        b.append(&gtk::Label::builder().label(body).wrap(true).justify(gtk::Justification::Center).max_width_chars(36).css_classes(["dim-label"]).build());
    }
    if let Some((l, on)) = action {
        let btn = gtk::Button::builder().label(l).css_classes(["pill", "suggested-action"]).halign(gtk::Align::Center).build();
        btn.connect_clicked(move |_| on());
        b.append(&btn);
    }
    b
}

/// How wide a sheet asks to be: `most`, or the window where that's narrower. (Its height is measured at this width: at 480
/// on a phone the text took fewer lines than on the page, and the buttons stood on the edge of the screen.)
pub fn sheet_width(parent: &impl IsA<gtk::Widget>, most: i32) -> i32 {
    match parent.as_ref().root().map_or(0, |r| r.width()) {
        w if w > 0 => w.min(most),
        _ => most,
    }
}

/// Picks one of [options] in a bottom sheet (ChoiceSheet); the current one has a check mark.
pub fn choice_sheet<T: Clone + PartialEq + 'static>(parent: &impl IsA<gtk::Widget>, title: &str, options: Vec<(T, String)>, selected: Option<T>, on: impl Fn(T) + 'static) -> adw::Dialog {
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).margin_start(12).margin_end(12).margin_bottom(16).build();
    let d = adw::Dialog::builder().content_width(sheet_width(parent, 480)).title(title).build();
    let tv = adw::ToolbarView::new();
    tv.add_top_bar(&adw::HeaderBar::new());
    let sc = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).max_content_height(560).child(&list).build();
    tv.set_content(Some(&sc));
    d.set_child(Some(&tv));
    let on = Rc::new(on);
    for (v, name) in options {
        let r = adw::ActionRow::builder().title(glib::markup_escape_text(&name)).activatable(true).build();
        r.set_title_lines(0);
        if selected.as_ref() == Some(&v) {
            r.add_suffix(&gtk::Image::from_icon_name("object-select-symbolic"));
        }
        let (d2, on) = (d.clone(), on.clone());
        r.connect_activated(move |_| {
            d2.close();
            on(v.clone());
        });
        list.append(&r);
    }
    d.present(Some(parent));
    d
}

/// A small, bold, spaced label above a group of things (CtrlLabel).
pub fn ctrl_label(text: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text.to_uppercase()).xalign(0.0).css_classes(["ctrl-label"]).build();
    l.set_wrap(true);
    l
}

pub fn icon(name: &str, size: i32, classes: &[&str]) -> gtk::Image {
    let i = gtk::Image::from_icon_name(name);
    i.set_pixel_size(size);
    for c in classes {
        i.add_css_class(c);
    }
    i
}

/// A square icon button (CtrlSquareButton): 44 px, a hairline border, a tooltip.
pub fn square_button(icon_name: &str, tooltip: &str, on: impl Fn() + 'static) -> gtk::Button {
    let b = gtk::Button::builder().icon_name(icon_name).tooltip_text(tooltip).css_classes(["square-button"]).valign(gtk::Align::Center).build();
    b.update_property(&[gtk::accessible::Property::Label(tooltip)]);
    b.connect_clicked(move |_| on());
    b
}

/// A full-width button with an icon and a label: [accent] for the main action, else outlined.
pub fn wide_button(icon_name: &str, text: &str, accent: bool, on: impl Fn() + 'static) -> gtk::Button {
    let content = adw::ButtonContent::builder().icon_name(icon_name).label(text).build();
    let b = gtk::Button::builder().child(&content).css_classes([if accent { "accent-button" } else { "outline-button" }]).build();
    b.connect_clicked(move |_| on());
    b
}

// ---------- SumCtrl additions (Forms.kt) ----------

/// A white card (CtrlCard); [flush] for no padding (result rows).
pub fn ctrl_card(flush: bool) -> gtk::Box {
    let b = vbox(0);
    b.add_css_class("ctrl-card");
    if flush {
        b.add_css_class("flush");
    }
    b
}

/// What a number field keeps of [t]: a copied "12,5 %" in a % field or "1 234,50 €" in a € field is
/// the number in it. None when there is anything else in it, and the field stays as it was.
fn number_typed(t: &str, suffix: Option<&str>, decimals: bool) -> Option<String> {
    let sign = |c: char| if c == '−' { '-' } else { c };
    let t = t.trim();
    let t = match suffix {
        Some(s) => t.strip_suffix(s).or_else(|| t.strip_prefix(s)).unwrap_or(t),
        None => t,
    };
    let kept: String = t.chars().filter(|c| !c.is_whitespace()).map(sign).collect();
    kept.chars().all(|c| c.is_ascii_digit() || (decimals && matches!(c, ',' | '.' | '-'))).then_some(kept)
}

/// A number field (NumberInput): a label, an optional suffix (€, %), and only digits, "," "." and
/// "-" (or only digits without [decimals]), at most 14 characters. [on] gets every valid change.
pub fn number_input(title: &str, value: &str, suffix: Option<&str>, decimals: bool, placeholder: Option<&str>, on: impl Fn(String) + 'static) -> gtk::ListBox {
    number_input_max(title, value, suffix, decimals, placeholder, 14, on)
}

pub fn number_input_max(title: &str, value: &str, suffix: Option<&str>, decimals: bool, placeholder: Option<&str>, max: usize, on: impl Fn(String) + 'static) -> gtk::ListBox {
    let e = adw::EntryRow::builder().title(title).text(value).input_purpose(if decimals { gtk::InputPurpose::Number } else { gtk::InputPurpose::Digits }).build();
    if let Some(s) = suffix {
        e.add_suffix(&gtk::Label::builder().label(s).css_classes(["mono", "dim-label"]).build());
    }
    if let Some(p) = placeholder {
        // Shown under the label while the field is empty.
        if let Some(text) = e.delegate().and_then(|d| d.downcast::<gtk::Text>().ok()) {
            text.set_placeholder_text(Some(p));
        }
    }
    name_fits(&e);
    let last = Rc::new(std::cell::RefCell::new(value.to_string()));
    let on = Rc::new(on);
    let unit = suffix.map(str::to_string);
    // A text that is no number (yet), like "5-3", is marked: there is no result with it.
    let mark = |e: &adw::EntryRow| {
        let t = e.text();
        if t.is_empty() || crate::data::numfmt::parse(&t).is_some() { e.remove_css_class("error") } else { e.add_css_class("error") }
    };
    mark(&e);
    e.connect_changed(move |e| {
        let t = e.text().to_string();
        let kept = number_typed(&t, unit.as_deref(), decimals).filter(|k| k.chars().count() <= max);
        if let Some(k) = kept.as_ref().filter(|k| **k != t && **k != *last.borrow()) {
            // (Comes back here with the bare number.)
            let before = t.chars().take(e.position().max(0) as usize).filter(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | '−')).count();
            e.set_text(k);
            e.set_position(before as i32);
            return;
        }
        if kept.as_ref() != Some(&t) {
            let prev = last.borrow().clone();
            let pos = e.position();
            e.set_text(&prev);
            e.set_position((pos - 1).max(0));
            return;
        }
        if *last.borrow() == t {
            return;
        }
        last.replace(t.clone());
        mark(e);
        on(t);
    });
    let lb = gtk::ListBox::builder().css_classes(["boxed-list"]).selection_mode(gtk::SelectionMode::None).hexpand(true).build();
    lb.append(&e);
    lb
}

/// The name of a field gets smaller letters when it is wider than the field.
fn name_fits(e: &adw::EntryRow) {
    fn names(w: &gtk::Widget, title: &str, found: &mut Vec<gtk::Label>) {
        let mut c = w.first_child();
        while let Some(ch) = c {
            match ch.downcast_ref::<gtk::Label>() {
                Some(l) if l.text() == title => found.push(l.clone()),
                _ => names(&ch, title, found),
            }
            c = ch.next_sibling();
        }
    }
    let mut found = vec![];
    names(e.upcast_ref(), &e.title(), &mut found);
    for l in found {
        crate::ui::fit::when_sized(&l, |l, _| {
            let l = l.clone();
            glib::idle_add_local_once(move || {
                // (The pencil stands in the same box: the typed text has the room beside it, and so has the name.)
                let text = l.parent().and_then(|p| std::iter::successors(p.first_child(), |c| c.next_sibling()).find(|c| c.is::<gtk::Text>()));
                let room = text.or(l.parent()).map_or(0, |w| w.width());
                l.set_attributes(None);
                l.set_ellipsize(gtk::pango::EllipsizeMode::None);
                let whole = l.measure(gtk::Orientation::Horizontal, -1).1;
                l.set_ellipsize(gtk::pango::EllipsizeMode::End);
                if room > 0 && whole > room {
                    let small = gtk::pango::AttrList::new();
                    small.insert(gtk::pango::AttrFloat::new_scale(f64::max(room as f64 / whole as f64 * 0.97, 0.65)));
                    l.set_attributes(Some(&small));
                }
            });
        });
    }
}

#[cfg(test)]
mod number_tests {
    use super::number_typed;

    #[test]
    fn a_copied_number_loses_its_unit() {
        let n = |t: &str, s: &str| number_typed(t, Some(s), true);
        assert_eq!(n("12,5 %", "%").as_deref(), Some("12,5"));
        assert_eq!(n("12,5\u{a0}%", "%").as_deref(), Some("12,5"));
        assert_eq!(n("1\u{202f}234,50 €", "€").as_deref(), Some("1234,50"));
        assert_eq!(n("€ −3.20", "€").as_deref(), Some("-3.20"));
        assert_eq!(n("12,5", "%").as_deref(), Some("12,5"));
        assert_eq!(n("", "%").as_deref(), Some(""));
        // Another unit, letters and sums are not taken.
        for t in ["12 €", "12a", "5+3", "12 %%", "1e5"] {
            assert_eq!(n(t, "%"), None, "{t}");
        }
        assert_eq!(number_typed("12 %", None, true), None);
        assert_eq!(number_typed("1 200", None, false).as_deref(), Some("1200"));
        assert_eq!(number_typed("1,5", None, false), None);
    }
}

/// The entry row inside a [number_input].
pub fn entry_of(lb: &gtk::ListBox) -> Option<adw::EntryRow> {
    lb.row_at_index(0).and_then(|r| r.downcast::<adw::EntryRow>().ok())
}

/// A row of chips to pick one value (Chips): the selected one is filled with the accent.
pub fn choice_chips<T: Clone + PartialEq + 'static>(options: Vec<(T, String)>, selected: Option<T>, on: impl Fn(T) + 'static) -> (gtk::ScrolledWindow, Rc<dyn Fn(Option<T>)>) {
    let row = hbox(8);
    let on = Rc::new(on);
    let mut buttons: Vec<(T, gtk::ToggleButton)> = vec![];
    for (v, label_text) in options {
        let b = gtk::ToggleButton::builder().label(label_text).css_classes(["choice-chip"]).active(selected.as_ref() == Some(&v)).build();
        let (on, v2) = (on.clone(), v.clone());
        b.connect_clicked(move |b| {
            if b.widget_name() == "quiet" {
                return;
            }
            on(v2.clone());
        });
        row.append(&b);
        buttons.push((v, b));
    }
    let buttons = Rc::new(buttons);
    let set: Rc<dyn Fn(Option<T>)> = {
        let buttons = buttons.clone();
        Rc::new(move |sel: Option<T>| {
            for (v, b) in buttons.iter() {
                b.set_widget_name("quiet");
                b.set_active(sel.as_ref() == Some(v));
                b.set_widget_name("");
            }
        })
    };
    let sc = gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).hscrollbar_policy(gtk::PolicyType::External).child(&row).build();
    (sc, set)
}

/// A tappable field with a small label above its value (PickerField).
pub fn picker_field(title: &str, value: &str, icon_name: Option<&str>, on: impl Fn() + 'static) -> (gtk::Button, gtk::Label) {
    let b = gtk::Button::builder().css_classes(["picker-field"]).build();
    let h = hbox(12);
    let v = vbox(2);
    v.set_hexpand(true);
    v.set_valign(gtk::Align::Center);
    v.append(&label(title, &["picker-label"]));
    let value_label = label(value, &[]);
    v.append(&value_label);
    h.append(&v);
    h.append(&gtk::Image::from_icon_name(icon_name.unwrap_or("pan-down-symbolic")));
    b.set_child(Some(&h));
    b.connect_clicked(move |_| on());
    (b, value_label)
}

/// One line of a results card (ResultRow): the label and the value; [emphasis] for the main one.
///
/// The value goes on a line of its own when both don't fit next to each other (large text), rather than
/// breaking the label's words.
pub fn result_row(label_text: &str, value: &str, emphasis: bool) -> gtk::Box {
    let r = hbox(0);
    r.add_css_class("result-row");
    if emphasis {
        r.add_css_class("emphasis");
    }
    let line = adw::WrapBox::builder().child_spacing(12).line_spacing(2).justify(adw::JustifyMode::Fill).justify_last_line(true).hexpand(true).build();
    line.append(&label(label_text, &["result-label"]));
    // (The main one stays on one line with its currency, in smaller letters if need be.)
    let value = if emphasis { value.replace(' ', "\u{a0}") } else { value.to_string() };
    let v = gtk::Label::builder().label(value).xalign(1.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["result-value"]).build();
    line.append(&v);
    // (A large amount at a large text size: smaller letters, not a line break between its digits.)
    let within = line.downgrade();
    crate::ui::fit::when_sized(&v, move |l, width| {
        let room = within.upgrade().map_or(0, |x| x.width());
        word_fits(l, if room > 0 { room.min(width) } else { width - 80 });
    });
    r.append(&line);
    r
}

/// A filled, rounded button (PillButton).
pub fn pill_button(text: &str, on: impl Fn() + 'static) -> gtk::Button {
    let l = gtk::Label::builder().label(text).wrap(true).natural_wrap_mode(gtk::NaturalWrapMode::None).justify(gtk::Justification::Center).build();
    let b = gtk::Button::builder().child(&l).css_classes(["pill-button"]).halign(gtk::Align::Start).build();
    b.connect_clicked(move |_| on());
    b
}

/// A small, muted note under a form (FieldNote).
pub fn field_note(text: &str) -> gtk::Label {
    label(text, &["field-note"])
}

/// A text view knows how tall its text is only once it has its width, and what it stands in doesn't ask again: after the
/// screen was turned, the last lines of a text were gone or had a gap below them. So it asks when its width changes.
pub fn follows_width(view: &gtk::TextView) {
    use gtk::prelude::*;
    let Some(a) = view.hadjustment() else { return };
    let (width, view) = (std::cell::Cell::new(0.0), view.downgrade());
    a.connect_page_size_notify(move |a| {
        let before = width.replace(a.page_size());
        if let (Some(v), true) = (view.upgrade(), before != a.page_size()) {
            // (After this layout.)
            v.add_tick_callback(|v, _| {
                v.queue_resize();
                gtk::glib::ControlFlow::Break
            });
        }
    });
}
