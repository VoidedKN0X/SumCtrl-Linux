// SPDX-License-Identifier: GPL-3.0-only
//! The calculator (CalcScreen.kt): the sum and its live result at the top, the scientific keys
//! (folded away by default) and the keypad at the bottom. Finished sums go to History.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::data::dec::Dec;
use crate::data::editor::CalcState;
use crate::data::engine::{self as en, CalcError};
use crate::data::numfmt::NumFmt;
use crate::data::{history, render, settings, values};
use crate::events::{self, Event};
use crate::i18n::t;
use crate::ui::readout::Readout;
use crate::ui::widgets::*;
use crate::ui::window::Window;

thread_local! {
    /// The calculator's line. Kept here so it survives switching tabs and rebuilding the screen.
    static STATE: RefCell<CalcState> = RefCell::new(CalcState::default());
    static VIEW: RefCell<Option<CalcView>> = const { RefCell::new(None) };
}

pub fn state() -> CalcState {
    STATE.with(|s| s.borrow().clone())
}

fn set_state(s: CalcState) {
    STATE.with(|c| c.replace(s));
    refresh();
}

/// "Forgot PIN?": the current sum goes too.
pub fn reset_state() {
    set_state(CalcState::default());
}

fn refresh() {
    if let Some(v) = VIEW.with(|v| v.borrow().clone()) {
        v.update();
    }
}

/// A key press at the cursor (or the end of the line).
fn press(change: impl Fn(&CalcState) -> CalcState) {
    crate::app::key_tick();
    let s = state();
    set_state(s.edit(change));
}

/// AC clears the whole line, wherever the cursor is.
fn clear_all() {
    crate::app::key_tick();
    set_state(state().clear());
}

fn equals() {
    crate::app::key_tick();
    let st = settings::load();
    let cur = state();
    let (next, result) = cur.equals(st.degrees, &values::lookup());
    if let Some(r) = result
        && st.save_history {
            history::add(cur.tokens.clone(), r.to_plain_string());
        }
    set_state(next);
}

#[derive(Clone, Copy)]
enum MemoryKey {
    Clear,
    Recall,
    Add,
    Subtract,
}

fn memory(key: MemoryKey) {
    crate::app::key_tick();
    let st = settings::load();
    match key {
        MemoryKey::Clear => values::clear_memory(),
        MemoryKey::Recall => {
            if values::memory().is_some() {
                set_state(state().edit(|s| s.constant(en::MEMORY)));
            }
        }
        MemoryKey::Add | MemoryKey::Subtract => {
            if let Some(v) = state().current_value(st.degrees, &values::lookup()) {
                values::add_to_memory(&if matches!(key, MemoryKey::Add) { v } else { v.neg() });
            }
        }
    }
}

pub fn error_text(e: CalcError) -> &'static str {
    match e {
        CalcError::Syntax => t("Not a complete sum"),
        CalcError::DivZero => t("Can't divide by zero"),
        CalcError::Domain => t("No answer for that"),
        CalcError::TooBig => t("Number too big"),
        CalcError::UnknownValue => t("That named value no longer exists"),
    }
}

/// The accent colour for the cursor, as the theme shows it.
fn accent() -> gtk::gdk::RGBA {
    crate::theme::palette().accent_rgba()
}

#[derive(Clone)]
pub struct CalcView(Rc<Inner>);

struct Inner {
    win: Window,
    above: gtk::Label,
    readout: Readout,
    cursor_note: gtk::Label,
    below: gtk::Label,
    deg_chip: gtk::Button,
    sci_chip: gtk::Button,
    sci_icon: gtk::Image,
    mem_flag: gtk::Label,
    sci_revealer: gtk::Revealer,
    sci_grid: gtk::Grid,
    main_grid: gtk::Grid,
    portrait: gtk::Box,
    landscape: gtk::Box,
    pad: gtk::Box,
    display: gtk::Box,
    content: gtk::Box,
    inverse: Cell<bool>,
    tab_bar: Cell<bool>,
    size: Cell<(i32, i32)>,
    beside: Cell<bool>,
    /// The text size and room the keys were laid out with last; nothing is done again while these stay.
    laid: Cell<Option<Laid>>,
    /// The room of a key (main, scientific) its text was fitted to, and the text size.
    fitted: Cell<[Option<(i32, i32, i32)>; 2]>,
    /// A look at the sum's room is on its way (one at a time, however fast the keys are pressed).
    looking: Cell<bool>,
    /// The sum is smaller than its class says.
    shrunk: Cell<bool>,
    flipped: Cell<bool>,
    flip_anim: RefCell<Option<adw::TimedAnimation>>,
    main_keys: RefCell<Vec<gtk::Button>>,
    sci_keys: RefCell<Vec<gtk::Button>>,
}

pub struct ViewParts {
    pub root: gtk::Overlay,
    pub history_button: gtk::Button,
    view: CalcView,
}

impl std::ops::Deref for ViewParts {
    type Target = CalcView;
    fn deref(&self) -> &CalcView {
        &self.view
    }
}

impl Clone for ViewParts {
    fn clone(&self) -> Self {
        ViewParts { root: self.root.clone(), history_button: self.history_button.clone(), view: self.view.clone() }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Laid {
    size: (i32, i32),
    display_min: i32,
    scientific: bool,
    tab_bar: bool,
    text: i32,
}

/// The size of the system's text.
fn text_size() -> i32 {
    gtk::Settings::default().map_or(0, |s| s.gtk_xft_dpi())
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Number,
    Operator,
    Function,
    Equals,
    Clear,
}

fn key(label_text: &str, kind: Kind, small: bool, description: Option<&str>, on: impl Fn() + 'static) -> gtk::Button {
    let b = gtk::Button::builder().label(label_text).css_classes(["key"]).hexpand(true).focus_on_click(false).build();
    b.add_css_class(match kind {
        Kind::Number => "number",
        Kind::Operator => "operator",
        Kind::Function => "function",
        Kind::Equals => "equals",
        Kind::Clear => "clear",
    });
    if small {
        b.add_css_class("small");
    }
    b.update_property(&[gtk::accessible::Property::Label(description.unwrap_or(label_text))]);
    if let Some(d) = description {
        b.set_tooltip_text(Some(d));
    }
    b.connect_clicked(move |_| on());
    b
}

/// The text of a key gets smaller when the key has no room for it (large text): the keypad was wider than the screen then.
fn fit_text(b: &gtk::Button, width: f64, height: f64) {
    let Some(l) = b.child().and_downcast::<gtk::Label>() else { return };
    l.set_attributes(None);
    let (w, h) = (l.measure(gtk::Orientation::Horizontal, -1).0 as f64, l.measure(gtk::Orientation::Vertical, -1).0 as f64);
    // (2 for the border, else the keys were a little higher than their room and the page could be scrolled.)
    let scale = ((width - 2.0) / w.max(1.0)).min((height - 2.0) / h.max(1.0));
    if scale < 1.0 {
        let small = gtk::pango::AttrList::new();
        small.insert(gtk::pango::AttrFloat::new_scale(scale * 0.96));
        l.set_attributes(Some(&small));
    }
}

fn num(d: &'static str) -> gtk::Button {
    key(d, Kind::Number, false, None, move || press(|s| s.digit(d)))
}

fn op(o: &'static str) -> gtk::Button {
    key(o, Kind::Operator, false, None, move || press(|s| s.operator(o)))
}

fn fn_key(label_text: &str, token: &'static str) -> gtk::Button {
    key(label_text, Kind::Function, true, None, move || press(|s| s.function(token)))
}

/// x², x³ and xʸ only follow a number (or a result).
fn raise(label_text: &str, exponent: Option<&'static str>) -> gtk::Button {
    key(label_text, Kind::Function, true, None, move || {
        press(|s| {
            if !s.evaluated && !en::ends_operand(s.tokens.last().map(|x| x.as_str())) {
                return s.clone();
            }
            let p = s.operator(en::POWER);
            match exponent {
                Some(e) => p.digit(e),
                None => p,
            }
        })
    })
}

/// 10^( — a new "10" even right after another number, so it reads as 5×10^(…).
fn power_of_ten(s: &CalcState) -> CalcState {
    let start = if !s.evaluated && en::ends_operand(s.tokens.last().map(|x| x.as_str())) { s.operator(en::TIMES) } else { s.clone() };
    start.digit("1").digit("0").operator(en::POWER).open()
}

fn fill(grid: &gtk::Grid, rows: Vec<Vec<gtk::Button>>) -> Vec<gtk::Button> {
    while let Some(c) = grid.first_child() {
        grid.remove(&c);
    }
    let mut all = vec![];
    for (r, row) in rows.into_iter().enumerate() {
        for (c, b) in row.into_iter().enumerate() {
            grid.attach(&b, c as i32, r as i32, 1, 1);
            all.push(b);
        }
    }
    all
}

fn main_rows(fmt: &NumFmt) -> Vec<Vec<gtk::Button>> {
    let point = fmt.decimal.to_string();
    vec![
        vec![key("AC", Kind::Clear, false, Some(t("Clear all")), clear_all), key("( )", Kind::Operator, false, None, || press(|s| s.bracket())), key("%", Kind::Operator, false, None, || press(|s| s.postfix(en::PERCENT))), op(en::DIVIDE)],
        vec![num("7"), num("8"), num("9"), op(en::TIMES)],
        vec![num("4"), num("5"), num("6"), op(en::MINUS)],
        vec![num("1"), num("2"), num("3"), op(en::PLUS)],
        vec![key("±", Kind::Number, false, None, || press(|s| s.negate())), num("0"), key(&point, Kind::Number, false, None, || press(|s| s.point())), key("=", Kind::Equals, false, None, equals)],
    ]
}

impl CalcView {
    fn sci_rows(&self) -> Vec<Vec<gtk::Button>> {
        let inv = self.0.inverse.get();
        let me = self.clone();
        let inv_key = key("INV", Kind::Function, true, None, move || {
            me.0.inverse.set(!me.0.inverse.get());
            me.rebuild_sci();
        });
        if inv {
            inv_key.add_css_class("active");
        }
        let win = self.0.win.clone();
        vec![
            vec![inv_key, if inv { fn_key("sin⁻¹", "asin(") } else { fn_key("sin", "sin(") }, if inv { fn_key("cos⁻¹", "acos(") } else { fn_key("cos", "cos(") }, if inv { fn_key("tan⁻¹", "atan(") } else { fn_key("tan", "tan(") }, key("π", Kind::Function, true, None, || press(|s| s.constant(en::PI)))],
            vec![
                if inv { key("eˣ", Kind::Function, true, None, || press(|s| s.constant(en::E).operator(en::POWER).open())) } else { fn_key("ln", "ln(") },
                if inv { key("10ˣ", Kind::Function, true, None, || press(power_of_ten)) } else { fn_key("log", "log(") },
                fn_key("√", "√("),
                if inv { raise("x³", Some("3")) } else { raise("x²", Some("2")) },
                raise("xʸ", None),
            ],
            vec![
                key("(", Kind::Function, true, None, || press(|s| s.open())),
                key(")", Kind::Function, true, None, || press(|s| s.close())),
                key("!", Kind::Function, true, None, || press(|s| s.postfix(en::FACTORIAL))),
                key("e", Kind::Function, true, None, || press(|s| s.constant(en::E))),
                key("Ans", Kind::Function, true, None, || press(|s| s.constant(en::ANS))),
            ],
            // Memory and named values.
            vec![
                key("MC", Kind::Function, true, Some(t("Clear memory")), || memory(MemoryKey::Clear)),
                key("MR", Kind::Function, true, Some(t("Use the memory in the sum")), || memory(MemoryKey::Recall)),
                key("M+", Kind::Function, true, Some(t("Add to memory")), || memory(MemoryKey::Add)),
                key("M−", Kind::Function, true, Some(t("Subtract from memory")), || memory(MemoryKey::Subtract)),
                key("x=", Kind::Function, true, Some(t("Named values")), move || crate::ui::sheets::values_sheet(&win)),
            ],
        ]
    }

    fn rebuild_sci(&self) {
        let keys = fill(&self.0.sci_grid, self.sci_rows());
        self.0.sci_keys.replace(keys);
        self.new_keys(1);
        self.layout_keys();
    }

    fn rebuild_main(&self) {
        let keys = fill(&self.0.main_grid, main_rows(&NumFmt::current()));
        self.0.main_keys.replace(keys);
        self.new_keys(0);
        self.layout_keys();
    }

    /// New keys: laid out and fitted whatever was done before.
    fn new_keys(&self, which: usize) {
        let mut f = self.0.fitted.get();
        f[which] = None;
        self.0.fitted.set(f);
        self.0.laid.set(None);
    }

    pub fn set_tab_bar(&self, on: bool) {
        self.0.tab_bar.set(on);
        self.layout_keys();
    }

    /// Key sizes from the space there is (CalcScreen's BoxWithConstraints).
    fn layout_keys(&self) {
        let (w, h) = self.0.size.get();
        if w <= 0 || h <= 0 {
            return;
        }
        // A phone on its side: too low for the sum above the keys, so it stands beside them.
        let beside = w > h && h < 480;
        // What the sum, the result and the DEG/SCI row need at least (Android counts 150 dp).
        let display_min = if beside { 150 } else { self.0.display.measure(gtk::Orientation::Vertical, w).0.max(150) };
        let sci = settings::load().scientific;
        let text = text_size();
        let now = Laid { size: (w, h), display_min, scientific: sci, tab_bar: self.0.tab_bar.get(), text };
        if self.0.laid.replace(Some(now)) == Some(now) {
            return;
        }
        let display_min = display_min as f64;
        let (w, h) = (w as f64, h as f64);
        let clearance = if self.0.tab_bar.get() { 96.0 } else { 0.0 };
        let gap = 8.0;
        let landscape = w > h;
        self.0.content.set_orientation(if beside { gtk::Orientation::Horizontal } else { gtk::Orientation::Vertical });
        if self.0.beside.replace(beside) != beside {
            // (No room for the hint beside the keys: it pushed the result and the delete key off the screen.)
            self.0.cursor_note.set_visible(state().cursor.is_some() && !beside);
            self.size_of_line();
        }
        self.0.display.set_margin_bottom(if beside { clearance as i32 } else { 0 });
        let (key_h, sci_h) = if beside {
            let kh = ((h - clearance - 12.0 - gap * 4.0) / 5.0).clamp(28.0, 64.0);
            (kh, kh * 5.0 / 4.0 + gap / 4.0)
        } else if landscape {
            let avail = (h - (display_min - 60.0).max(90.0) - clearance - 12.0).max(150.0);
            let kh = ((avail - gap * 4.0) / 5.0).clamp(32.0, 64.0);
            (kh, kh * 5.0 / 4.0 + gap / 4.0)
        } else {
            let key_w = (w.min(640.0) - 32.0 - gap * 3.0) / 4.0;
            let sci_rows = if sci { 4.0 } else { 0.0 };
            let avail = h - display_min - clearance - 12.0;
            let units = 5.0 + sci_rows * 0.62;
            let gaps = gap * (4.0 + sci_rows);
            let kh = (key_w * 0.82).min((avail - gaps) / units).max(28.0);
            (kh, kh * 0.62)
        };
        let pad_w = if beside { (w * 0.64).min(640.0) } else { w.min(640.0) };
        self.0.pad.set_width_request(if beside { pad_w as i32 - 40 } else { -1 });
        // (Both widths are given: else the keypad made room for a longer sum and the keys moved under the finger.)
        self.0.display.set_width_request(if beside { (w - pad_w) as i32 - 40 } else { -1 });
        if let Some(clamp) = self.0.pad.parent() {
            clamp.set_hexpand(!beside);
        }
        let keys_w = if landscape { (pad_w - 40.0 - 16.0) / 9.0 * 4.0 } else { pad_w - 40.0 };
        let sci_w = if landscape { keys_w / 4.0 * 5.0 } else { keys_w };
        let rooms = [((keys_w - gap * 3.0) / 4.0, key_h), ((sci_w - gap * 4.0) / 5.0, sci_h)];
        let fitted = rooms.map(|(w, h)| Some((w as i32, h as i32, text)));
        let before = self.0.fitted.replace(fitted);
        for (i, keys) in [&self.0.main_keys, &self.0.sci_keys].into_iter().enumerate() {
            if before[i] == fitted[i] {
                continue;
            }
            for b in keys.borrow().iter() {
                b.set_size_request(-1, rooms[i].1 as i32);
                fit_text(b, rooms[i].0, rooms[i].1);
            }
        }
        // Side by side in landscape: scientific keys on the left, the keypad on the right.
        let in_landscape = self.0.sci_grid.parent().is_some_and(|p| p == self.0.landscape);
        // (The room to the keypad below; beside it, it made the page 8 px too high, so that it could be scrolled.)
        self.0.sci_grid.set_margin_bottom(if landscape { 0 } else { 8 });
        if landscape != in_landscape {
            for g in [self.0.sci_grid.upcast_ref::<gtk::Widget>(), self.0.main_grid.upcast_ref()] {
                if let Some(p) = g.parent() {
                    if let Ok(b) = p.clone().downcast::<gtk::Box>() {
                        b.remove(g);
                    } else if let Ok(r) = p.downcast::<gtk::Revealer>() {
                        r.set_child(gtk::Widget::NONE);
                    }
                }
            }
            if landscape {
                self.0.sci_grid.set_hexpand(true);
                self.0.landscape.append(&self.0.sci_grid);
                self.0.landscape.append(&self.0.main_grid);
                self.0.pad.remove(&self.0.portrait);
                self.0.pad.append(&self.0.landscape);
            } else {
                self.0.sci_revealer.set_child(Some(&self.0.sci_grid));
                self.0.portrait.append(&self.0.main_grid);
                self.0.pad.remove(&self.0.landscape);
                self.0.pad.append(&self.0.portrait);
            }
        }
        self.0.sci_chip.set_visible(!landscape);
        self.0.sci_revealer.set_reveal_child(sci);
        self.0.pad.set_margin_bottom((clearance + 12.0) as i32);
    }

    /// The longer the line, the smaller its digits; beside the keys there is less room for it.
    fn size_of_line(&self) {
        let label = self.0.readout.label();
        let n = label.text().chars().count();
        for c in ["s56", "s46", "s36", "s30", "s26"] {
            label.remove_css_class(c);
        }
        label.add_css_class(match if self.0.beside.get() { n * 3 / 2 } else { n } {
            0..=9 => "s56",
            10..=12 => "s46",
            13..=16 => "s36",
            17..=24 => "s30",
            _ => "s26",
        });
        self.look_again();
    }

    /// Does the sum fit, and have the keys the right room? Measured two frames later: a new text size counts from the
    /// layout of the next one on.
    fn look_again(&self) {
        if self.0.looking.replace(true) {
            return;
        }
        let (v, second) = (self.clone(), Cell::new(false));
        self.0.display.add_tick_callback(move |_, _| {
            if !second.replace(true) {
                return glib::ControlFlow::Continue;
            }
            v.0.looking.set(false);
            v.fit_line();
            v.layout_keys();
            glib::ControlFlow::Break
        });
    }

    /// Beside the keys the whole sum and its result stay on the screen, smaller if they have to be (large text).
    fn fit_line(&self) {
        let labels = [self.0.readout.label(), self.0.above.clone(), self.0.below.clone()];
        if self.0.shrunk.replace(false) {
            for l in &labels {
                l.set_attributes(None);
            }
        }
        // A result is one number: smaller letters where it's wider than the screen, instead of a second line that begins
        // in the middle of it. And the live result isn't cut off.
        let one_line = |l: &gtk::Label, room: i32, now: f64| {
            let wide = l.create_pango_layout(Some(&l.text())).pixel_size().0;
            if room > 0 && f64::from(wide) * now > f64::from(room) {
                let small = gtk::pango::AttrList::new();
                small.insert(gtk::pango::AttrFloat::new_scale(f64::max(f64::from(room) / f64::from(wide) * 0.97, 0.3)));
                l.set_attributes(Some(&small));
                self.0.shrunk.set(true);
            }
        };
        // A message stands there in two lines, smaller where they'd be more.
        let message = |l: &gtk::Label, room: i32| {
            let larger = gtk::Settings::default().map_or(1.0, |s| f64::max(f64::from(s.gtk_xft_dpi()) / 98304.0, 1.0));
            let mut scale = 1.0;
            while room > 0 {
                let small = gtk::pango::AttrList::new();
                small.insert(gtk::pango::AttrFloat::new_scale(scale));
                let y = l.create_pango_layout(Some(&l.text()));
                y.set_attributes(Some(&small));
                y.set_width(room * gtk::pango::SCALE);
                y.set_wrap(gtk::pango::WrapMode::WordChar);
                l.set_attributes(Some(&small));
                self.0.shrunk.set(true);
                if y.line_count() <= 2 || scale * 0.9 < 0.53 / larger {
                    break;
                }
                scale *= 0.9;
            }
        };
        let live = |room: i32, now: f64| match state().error {
            Some(_) => message(&labels[2], room),
            None => one_line(&labels[2], room, now),
        };
        let (w, h) = self.0.size.get();
        if !self.0.beside.get() || h <= 0 {
            let room = self.0.display.width();
            live(room, 1.0);
            if state().evaluated {
                one_line(&labels[0], room, 1.0);
            }
            return;
        }
        // (The measured height has the margin below in it.)
        let room = h;
        // (The room for the text. The display is asked with its two margins.)
        let width = w - self.0.pad.width_request() - 80;
        // Does the sum fit in its four lines at this size?
        let label = self.0.readout.label();
        let whole = |scale: f64| {
            let l = label.create_pango_layout(Some(&label.text()));
            let size = gtk::pango::AttrList::new();
            size.insert(gtk::pango::AttrFloat::new_scale(scale));
            l.set_attributes(Some(&size));
            l.set_width(width * gtk::pango::SCALE);
            l.set_wrap(gtk::pango::WrapMode::Char);
            l.line_count() <= 4
        };
        let mut last = 1.0;
        for scale in [0.85, 0.7, 0.6, 0.5] {
            if whole(last) && self.0.display.measure(gtk::Orientation::Vertical, width + 40).0 <= room {
                break;
            }
            last = scale;
            let small = gtk::pango::AttrList::new();
            small.insert(gtk::pango::AttrFloat::new_scale(scale));
            for l in &labels {
                l.set_attributes(Some(&small));
            }
            self.0.shrunk.set(true);
        }
        live(width, last);
        if state().evaluated {
            one_line(&labels[0], width, last);
        }
    }

    /// Shows the state: the line (or the result), the sum above it, the live result or the error.
    pub fn update(&self) {
        let st = settings::load();
        let fmt = NumFmt::from(&st);
        let s = state();
        let vals = values::lookup();
        let preview = s.preview(st.degrees, &vals);
        let line = if s.evaluated { None } else { Some(render::line(&s.tokens, &fmt)) };
        let main = line.as_ref().map(|l| l.text.clone()).unwrap_or_else(|| fmt.result(&s.ans));
        let above = if s.evaluated && !s.previous.is_empty() { Some(format!("{} =", render::tokens(&s.previous, &fmt))) } else { None };
        self.0.above.set_label(above.as_deref().unwrap_or(""));
        self.0.above.set_visible(above.is_some());
        let label = self.0.readout.label();
        label.set_label(if main.is_empty() { "0" } else { &main });
        self.size_of_line();
        if main.is_empty() {
            label.add_css_class("empty");
        } else {
            label.remove_css_class("empty");
        }
        let cursor = match (&line, s.cursor) {
            (Some(l), Some(at)) => Some(l.offset_of(at)),
            _ => None,
        };
        self.0.readout.set_cursor(cursor, accent());
        self.0.cursor_note.set_visible(s.cursor.is_some() && !self.0.beside.get());
        let below = match s.error {
            // Easter egg: dividing by zero opens a small black hole.
            Some(CalcError::DivZero) => t("🕳️ You divided by zero. A black hole opened.").to_string(),
            Some(e) => error_text(e).to_string(),
            None => preview.as_ref().map(|p| format!("= {}", fmt.result(p))).unwrap_or_default(),
        };
        self.0.below.set_label(&below);
        // (A message may take two lines.)
        self.0.below.set_wrap(s.error.is_some());
        self.0.below.set_lines(if s.error.is_some() { 2 } else { -1 });
        if s.error.is_some() {
            self.0.below.add_css_class("error");
        } else {
            self.0.below.remove_css_class("error");
        }
        self.0.deg_chip.set_label(if st.degrees { t("DEG") } else { t("RAD") });
        self.0.sci_chip.set_tooltip_text(Some(if st.scientific { t("Hide scientific keys") } else { t("Show scientific keys") }));
        self.0.sci_icon.set_icon_name(Some(if st.scientific { "sumctrl-expand-more-symbolic" } else { "sumctrl-expand-less-symbolic" }));
        if st.scientific {
            self.0.sci_chip.add_css_class("active");
        } else {
            self.0.sci_chip.remove_css_class("active");
        }
        self.0.mem_flag.set_visible(values::state().memory.is_some());
        // Easter egg: the classic upside-down calculator words flip the display over.
        let digits: String = main.chars().filter(|c| c.is_ascii_digit()).collect();
        let flip = s.evaluated && (digits == "80085" || digits == "5318008");
        if flip != self.0.flipped.get() {
            self.0.flipped.set(flip);
            let r = self.0.readout.clone();
            let target = adw::CallbackAnimationTarget::new(move |v| r.set_angle(v));
            if let Some(old) = self.0.flip_anim.take() {
                old.pause();
            }
            let a = adw::TimedAnimation::new(&self.0.readout, self.0.readout.angle(), if flip { 180.0 } else { 0.0 }, 700, target);
            a.play();
            self.0.flip_anim.replace(Some(a));
        }
        // The sum above the result takes room from the keys.
        self.layout_keys();
    }

    /// The text to copy: the result after "=", else the live result.
    fn copy_text(&self) -> Option<String> {
        let st = settings::load();
        let fmt = NumFmt::from(&st);
        let s = state();
        if s.evaluated {
            return Some(fmt.plain(&s.ans));
        }
        s.preview(st.degrees, &values::lookup()).map(|p| fmt.plain(&p))
    }
}

pub fn view(win: &Window) -> ViewParts {
    let content = vbox(0);
    // The display: the sum, the live result, then DEG/RAD, SCI and backspace.
    let display = vbox(0);
    display.set_vexpand(true);
    display.set_hexpand(true);
    display.set_margin_start(20);
    display.set_margin_end(20);
    let disp = vbox(0);
    disp.set_vexpand(true);
    disp.set_valign(gtk::Align::End);
    disp.set_margin_top(8);
    disp.set_margin_bottom(8);
    let above = gtk::Label::builder().xalign(1.0).justify(gtk::Justification::Right).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).lines(3).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["above-line"]).margin_bottom(4).build();
    disp.append(&above);
    let readout = Readout::new();
    disp.append(&readout);
    let cursor_note = gtk::Label::builder().label(t("Typing at the cursor. Tap the end of the sum to type at the end again.")).xalign(1.0).justify(gtk::Justification::Right).wrap(true).css_classes(["cursor-note"]).visible(false).build();
    disp.append(&cursor_note);
    let below = gtk::Label::builder().xalign(1.0).justify(gtk::Justification::Right).wrap_mode(gtk::pango::WrapMode::WordChar).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["readout", "s24", "below"]).build();
    disp.append(&below);
    display.append(&disp);

    let modes = hbox(8);
    modes.set_margin_top(8);
    modes.set_margin_bottom(8);
    let deg_chip = gtk::Button::builder().label("DEG").css_classes(["mode-chip"]).tooltip_text(t("Switch between degrees and radians")).valign(gtk::Align::Center).build();
    deg_chip.connect_clicked(|_| {
        settings::update(|s| s.degrees = !s.degrees);
        events::emit(Event::Settings);
    });
    modes.append(&deg_chip);
    let sci_chip = gtk::Button::builder().css_classes(["mode-chip"]).valign(gtk::Align::Center).build();
    let sci_box = hbox(4);
    sci_box.append(&gtk::Label::new(Some(t("SCI"))));
    let sci_icon = gtk::Image::from_icon_name("sumctrl-expand-less-symbolic");
    sci_icon.set_pixel_size(16);
    sci_icon.add_css_class("dim-label");
    sci_box.append(&sci_icon);
    sci_chip.set_child(Some(&sci_box));
    sci_chip.connect_clicked(|_| {
        settings::update(|s| s.scientific = !s.scientific);
        events::emit(Event::Settings);
    });
    modes.append(&sci_chip);
    let mem_flag = gtk::Label::builder().label("M").css_classes(["memory-flag"]).tooltip_text(t("A number is in the memory")).visible(false).build();
    modes.append(&mem_flag);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    modes.append(&spacer);
    let back = gtk::Button::builder().icon_name("sumctrl-backspace-symbolic").css_classes(["backspace"]).tooltip_text(t("Delete")).valign(gtk::Align::Center).build();
    back.update_property(&[gtk::accessible::Property::Label(t("Delete"))]);
    back.connect_clicked(|_| press(|s| s.backspace()));
    // Long-press it to clear everything.
    let lp = gtk::GestureLongPress::new();
    lp.connect_pressed(|g, _, _| {
        crate::haptic::haptic(crate::app_id(), crate::haptic::FIRM);
        g.set_state(gtk::EventSequenceState::Claimed);
        clear_all();
    });
    back.add_controller(lp);
    modes.append(&back);
    display.append(&modes);
    content.append(&display);

    let sci_grid = gtk::Grid::builder().column_homogeneous(true).row_spacing(8).column_spacing(8).build();
    let main_grid = gtk::Grid::builder().column_homogeneous(true).row_spacing(8).column_spacing(8).hexpand(true).build();
    let sci_revealer = gtk::Revealer::builder().transition_type(gtk::RevealerTransitionType::SlideUp).child(&sci_grid).build();
    let portrait = vbox(0);
    sci_grid.set_margin_bottom(8);
    portrait.append(&sci_revealer);
    portrait.append(&main_grid);
    let landscape = hbox(16);
    let pad = vbox(0);
    // Gutter on both sides, as on Android.
    pad.set_margin_start(20);
    pad.set_margin_end(20);
    pad.append(&portrait);
    let clamp = adw::Clamp::builder().maximum_size(640).child(&pad).build();
    content.append(&clamp);

    let root = gtk::Overlay::new();
    // (In a scroller that never shows: the space there is counts, not what the keys took before the phone was turned.)
    root.set_child(Some(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::External).vscrollbar_policy(gtk::PolicyType::External).child(&content).build()));
    // Only to learn the size there is for the keys.
    let sizer = gtk::DrawingArea::builder().can_target(false).build();
    root.add_overlay(&sizer);
    root.set_measure_overlay(&sizer, false);

    let history_button = square_button("sumctrl-history-symbolic", t("History"), {
        let w = win.clone();
        move || crate::ui::sheets::history_sheet(&w)
    });

    let view = CalcView(Rc::new(Inner {
        win: win.clone(),
        above,
        readout: readout.clone(),
        cursor_note,
        below,
        deg_chip,
        sci_chip,
        sci_icon,
        mem_flag,
        sci_revealer,
        sci_grid,
        main_grid,
        portrait,
        landscape,
        pad,
        display: display.clone(),
        content: content.clone(),
        inverse: Cell::new(false),
        tab_bar: Cell::new(true),
        size: Cell::new((0, 0)),
        beside: Cell::new(false),
        laid: Cell::new(None),
        fitted: Cell::new([None; 2]),
        looking: Cell::new(false),
        shrunk: Cell::new(false),
        flipped: Cell::new(false),
        flip_anim: RefCell::new(None),
        main_keys: RefCell::new(vec![]),
        sci_keys: RefCell::new(vec![]),
    }));
    view.rebuild_main();
    view.rebuild_sci();
    {
        let v = view.clone();
        sizer.connect_resize(move |_, w, h| {
            if v.0.size.get() == (w, h) {
                return;
            }
            v.0.size.set((w, h));
            let v2 = v.clone();
            glib::idle_add_local_once(move || v2.layout_keys());
        });
    }
    // Another text size in the phone's settings while the app is open.
    if let Some(s) = gtk::Settings::default() {
        let v = Rc::downgrade(&view.0);
        s.connect_gtk_xft_dpi_notify(move |_| {
            if let Some(v) = v.upgrade() {
                CalcView(v).look_again();
            }
        });
    }
    // Tap the sum to put the cursor there; tapping a result makes it editable again.
    let tap = gtk::GestureClick::new();
    tap.connect_released(|g, _, x, y| {
        let Some(r) = g.widget().and_then(|w| w.downcast::<Readout>().ok()) else { return };
        let s = state();
        let fmt = NumFmt::current();
        if s.evaluated {
            if !s.tokens.is_empty() {
                crate::app::key_tick();
                set_state(s.move_cursor(s.tokens.len()));
            }
            return;
        }
        if s.tokens.is_empty() {
            return;
        }
        let line = render::line(&s.tokens, &fmt);
        let pos = line.position_at(r.offset_at(x, y));
        crate::app::key_tick();
        set_state(s.move_cursor(pos));
    });
    readout.add_controller(tap);
    // Long-press the display to copy the result.
    let lp = gtk::GestureLongPress::new();
    {
        let v = view.clone();
        lp.connect_pressed(move |g, _, _| {
            if let Some(text) = v.copy_text() {
                crate::haptic::haptic(crate::app_id(), crate::haptic::FIRM);
                g.set_state(gtk::EventSequenceState::Claimed);
                copy(&text);
                v.0.win.toast(t("Copied to the clipboard"));
            }
        });
    }
    disp.add_controller(lp);
    // A hardware keyboard types too, while the calculator shows and no text field has the focus.
    let keys = gtk::EventControllerKey::new();
    let root_weak = root.downgrade();
    keys.connect_key_pressed(move |c, k, _, m| {
        if m.intersects(gtk::gdk::ModifierType::CONTROL_MASK | gtk::gdk::ModifierType::ALT_MASK) {
            return glib::Propagation::Proceed;
        }
        if root_weak.upgrade().is_none_or(|r| !r.is_mapped()) {
            return glib::Propagation::Proceed;
        }
        let typing = c.widget().and_then(|w| w.downcast::<gtk::Window>().ok()).and_then(|w| gtk::prelude::GtkWindowExt::focus(&w)).is_some_and(|f| f.is::<gtk::Text>() || f.is::<gtk::TextView>());
        let sheet_open = c.widget().and_then(|w| w.downcast::<adw::ApplicationWindow>().ok()).is_some_and(|w| w.visible_dialog().is_some());
        if typing || sheet_open {
            return glib::Propagation::Proceed;
        }
        let Some(ch) = k.to_unicode().filter(|c| !c.is_control()) else {
            return match k {
                gtk::gdk::Key::BackSpace => {
                    press(|s| s.backspace());
                    glib::Propagation::Stop
                }
                gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter => {
                    equals();
                    glib::Propagation::Stop
                }
                gtk::gdk::Key::Delete => {
                    clear_all();
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            };
        };
        match ch {
            '0'..='9' => {
                let d: &'static str = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"][ch as usize - '0' as usize];
                press(move |s| s.digit(d));
            }
            '.' | ',' => press(|s| s.point()),
            '+' => press(|s| s.operator(en::PLUS)),
            '-' => press(|s| s.operator(en::MINUS)),
            '*' | 'x' => press(|s| s.operator(en::TIMES)),
            '/' => press(|s| s.operator(en::DIVIDE)),
            '^' => press(|s| s.operator(en::POWER)),
            '%' => press(|s| s.postfix(en::PERCENT)),
            '!' => press(|s| s.postfix(en::FACTORIAL)),
            '(' => press(|s| s.open()),
            ')' => press(|s| s.close()),
            '=' => equals(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    win.widget().add_controller(keys);

    for e in [Event::Settings, Event::Values] {
        let v = view.clone();
        let last_fmt = RefCell::new(NumFmt::current());
        events::on(e, &root, move || {
            // The decimal key follows the separator setting.
            let f = NumFmt::current();
            if *last_fmt.borrow() != f {
                last_fmt.replace(f);
                v.rebuild_main();
            }
            v.layout_keys();
            v.update();
        });
    }
    VIEW.with(|c| c.replace(Some(view.clone())));
    // The cursor is drawn in the accent: redrawn when light/dark or the wallpaper colour changes.
    thread_local! { static ON_THEME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    if !ON_THEME.with(|o| o.replace(true)) {
        crate::theme::on_change(|| {
            if let Some(v) = VIEW.with(|c| c.borrow().clone()) {
                v.update();
            }
        });
    }
    view.update();
    // For checking on a device: SUMCTRL_KEYS="12+3=" types those keys at start.
    if let Ok(keys) = crate::hook!("SUMCTRL_KEYS") {
        unsafe { std::env::remove_var("SUMCTRL_KEYS") };
        glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || type_keys(&keys));
    }
    ViewParts { root, history_button, view }
}

/// Types a test sequence: digits, + - * / ^ % ! ( ) . = ; "s" sin(, "r" √(, "p" π, "n" ±, "<" backspace, "c" AC, "|N" moves the cursor to N.
fn type_keys(keys: &str) {
    let mut chars = keys.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '0'..='9' => {
                let d: &'static str = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"][c as usize - '0' as usize];
                press(move |s| s.digit(d));
            }
            '.' => press(|s| s.point()),
            '+' => press(|s| s.operator(en::PLUS)),
            '-' => press(|s| s.operator(en::MINUS)),
            '*' => press(|s| s.operator(en::TIMES)),
            '/' => press(|s| s.operator(en::DIVIDE)),
            '^' => press(|s| s.operator(en::POWER)),
            '%' => press(|s| s.postfix(en::PERCENT)),
            '!' => press(|s| s.postfix(en::FACTORIAL)),
            '(' => press(|s| s.open()),
            ')' => press(|s| s.close()),
            's' => press(|s| s.function("sin(")),
            'r' => press(|s| s.function("√(")),
            'p' => press(|s| s.constant(en::PI)),
            'n' => press(|s| s.negate()),
            '<' => press(|s| s.backspace()),
            'c' => clear_all(),
            '=' => equals(),
            'M' => memory(MemoryKey::Add),
            '|' => {
                let mut n = String::new();
                while let Some(d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                    n.push(*d);
                    chars.next();
                }
                let s = state();
                set_state(s.move_cursor(n.parse().unwrap_or(0)));
            }
            _ => {}
        }
    }
}

/// Puts a number in at the cursor (a history result).
pub fn insert(v: &Dec) {
    set_state(state().edit(|s| s.insert(v)));
}

/// Puts a named value in at the cursor.
pub fn insert_value(name: &str) {
    let tok = en::variable_token(name);
    set_state(state().edit(|s| s.constant(&tok)));
}

/// The number the line stands for right now (saving a named value).
pub fn current_value() -> Option<Dec> {
    state().current_value(settings::load().degrees, &values::lookup())
}
