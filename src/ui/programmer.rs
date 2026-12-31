// SPDX-License-Identifier: GPL-3.0-only
//! Programmer mode (ProgrammerTool.kt): 64-bit whole numbers in hex, decimal, octal and binary at
//! once, with AND, OR, XOR, NOT, shifts and mod. Tap a base to type in it.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::data::programmer::{self as pg, ProgError, ProgState, Radix};
use crate::i18n::{f, t};
use crate::ui::widgets::*;
use crate::ui::window::Window;

struct View {
    state: RefCell<ProgState>,
    line: gtk::Label,
    error: gtk::Label,
    rows: Vec<(Radix, gtk::Box, gtk::Label)>,
    digits: RefCell<Vec<(char, gtk::Button)>>,
}

impl View {
    fn press(&self, change: impl Fn(&ProgState) -> ProgState) {
        crate::app::key_tick();
        let next = change(&self.state.borrow());
        self.state.replace(next);
        self.update();
    }

    fn update(&self) {
        let s = self.state.borrow().clone();
        let line = pg::render(&s.tokens);
        self.line.set_label(&if s.evaluated { format!("{line} =") } else if line.is_empty() { "0".into() } else { line.clone() });
        if s.evaluated || line.is_empty() {
            self.line.add_css_class("done");
        } else {
            self.line.remove_css_class("done");
        }
        match s.error {
            Some(e) => {
                self.error.set_label(match e {
                    ProgError::Syntax => t("Not a complete sum"),
                    ProgError::DivZero => t("Can't divide by zero"),
                    ProgError::Shift => t("Shift by 0 to 63 bits"),
                });
                self.error.set_visible(true);
            }
            None => self.error.set_visible(false),
        }
        let value = s.preview();
        for (r, row, l) in &self.rows {
            l.set_label(&value.map(|v| pg::format(v, *r)).unwrap_or_else(|| "—".into()));
            if *r == s.radix {
                row.add_css_class("on");
            } else {
                row.remove_css_class("on");
            }
        }
        for (d, b) in self.digits.borrow().iter() {
            b.set_sensitive(pg::digit_allowed(*d, s.radix));
        }
    }
}

pub fn page(_win: &Window) -> adw::NavigationPage {
    let root = vbox(0);
    root.set_margin_start(20);
    root.set_margin_end(20);
    root.set_margin_bottom(16);
    // The line as typed, and the error if "=" failed; below them the value in every base. All of it scrolls: 64 binary
    // digits at large text pushed the keys off the screen.
    let top = vbox(0);
    top.set_valign(gtk::Align::End);
    let line = gtk::Label::builder().label("0").xalign(1.0).justify(gtk::Justification::Right).wrap(true).wrap_mode(gtk::pango::WrapMode::Char).lines(3).ellipsize(gtk::pango::EllipsizeMode::Start).css_classes(["prog-line"]).build();
    top.append(&line);
    let error = gtk::Label::builder().xalign(1.0).css_classes(["mono", "error"]).visible(false).build();
    top.append(&error);
    let sc = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).child(&top).build();
    root.append(&sc);

    // (The base you type in is highlighted.)
    let bases = vbox(0);
    bases.set_margin_top(8);
    bases.set_margin_bottom(8);
    let view_cell: Rc<RefCell<Option<Rc<View>>>> = Rc::new(RefCell::new(None));
    let mut rows = vec![];
    for r in Radix::ALL {
        let row = hbox(8);
        row.add_css_class("radix-row");
        row.append(&gtk::Label::builder().label(r.name()).xalign(0.0).css_classes(["radix-name"]).build());
        let value = gtk::Label::builder().label("—").xalign(1.0).hexpand(true).justify(gtk::Justification::Right).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).css_classes(["radix-value"]).build();
        if r == Radix::Bin {
            value.add_css_class("bin");
        }
        row.append(&value);
        let b = gtk::Button::builder().child(&row).css_classes(["flat"]).tooltip_text(f("Type in {base}", &[("base", &r.name())])).build();
        b.set_has_frame(false);
        let vc = view_cell.clone();
        b.connect_clicked(move |_| {
            if let Some(v) = vc.borrow().clone() {
                v.press(|s| s.with_radix(r));
            }
        });
        bases.append(&b);
        rows.push((r, row, value));
    }
    top.append(&bases);

    let view = Rc::new(View { state: RefCell::new(ProgState::default()), line, error, rows, digits: RefCell::new(vec![]) });
    view_cell.replace(Some(view.clone()));

    // The keys.
    let grid = gtk::Grid::builder().column_homogeneous(true).row_homogeneous(true).row_spacing(6).column_spacing(6).build();
    let mk = |label_text: &str, accent: bool, description: Option<&str>, change: Rc<dyn Fn(&ProgState) -> ProgState>| {
        let b = gtk::Button::builder().label(label_text).css_classes(["pkey"]).focus_on_click(false).build();
        if label_text == "⌫" {
            // Not every font has the ⌫ sign.
            b.set_icon_name("sumctrl-backspace-symbolic");
        }
        // (With large text words of three letters made the keypad wider than the screen: smaller there, the digits stay big.)
        if label_text.chars().count() > 2 && crate::ui::widgets::large_text() {
            b.add_css_class("word");
        }
        if accent {
            b.add_css_class("equals");
        }
        b.update_property(&[gtk::accessible::Property::Label(description.unwrap_or(label_text))]);
        if let Some(d) = description {
            b.set_tooltip_text(Some(d));
        }
        let v = view.clone();
        b.connect_clicked(move |_| v.press(|s| change(s)));
        b
    };
    let digit = |d: char| {
        let b = mk(&d.to_string(), false, None, Rc::new(move |s: &ProgState| s.digit(d)));
        view.digits.borrow_mut().push((d, b.clone()));
        b
    };
    let op = |o: &'static str| mk(o, false, None, Rc::new(move |s: &ProgState| s.operator(o)));
    let rows: Vec<Vec<(gtk::Button, i32)>> = vec![
        "ABCDEF".chars().map(|c| (digit(c), 1)).collect(),
        vec![(op(pg::AND), 1), (op(pg::OR), 1), (op(pg::XOR), 1), (mk(pg::NOT, false, None, Rc::new(|s: &ProgState| s.not())), 1), (op(pg::SHL), 1), (op(pg::SHR), 1)],
        vec![(digit('7'), 1), (digit('8'), 1), (digit('9'), 1), (mk("( )", false, None, Rc::new(|s: &ProgState| s.bracket())), 1), (op(pg::MOD), 1), (op(pg::DIVIDE), 1)],
        vec![(digit('4'), 1), (digit('5'), 1), (digit('6'), 1), (mk("±", false, None, Rc::new(|s: &ProgState| s.negate())), 1), (mk("AC", false, None, Rc::new(|s: &ProgState| s.clear())), 1), (op(pg::TIMES), 1)],
        vec![(digit('1'), 1), (digit('2'), 1), (digit('3'), 1), (mk("⌫", false, Some(t("Delete")), Rc::new(|s: &ProgState| s.backspace())), 1), (op(pg::MINUS), 2)],
        vec![(digit('0'), 1), (mk("=", true, None, Rc::new(|s: &ProgState| s.finish())), 3), (op(pg::PLUS), 2)],
    ];
    for (r, row) in rows.into_iter().enumerate() {
        let mut c = 0;
        for (b, span) in row {
            b.set_size_request(-1, 52);
            grid.attach(&b, c, r as i32, span, 1);
            c += span;
        }
    }
    root.append(&grid);
    view.update();
    let clamp = adw::Clamp::builder().maximum_size(640).child(&root).build();
    // On its side there is no room for the keys below the values (only the values were on the screen): beside them.
    let bin = adw::BreakpointBin::builder().width_request(280).height_request(200).child(&clamp).build();
    let low = adw::Breakpoint::new(adw::BreakpointCondition::new_and(
        adw::BreakpointCondition::new_ratio(adw::BreakpointConditionRatioType::MinAspectRatio, 5, 4),
        adw::BreakpointCondition::new_length(adw::BreakpointConditionLengthType::MaxHeight, 520., adw::LengthUnit::Px),
    ));
    low.add_setter(&root, "orientation", Some(&gtk::Orientation::Horizontal.to_value()));
    low.add_setter(&root, "spacing", Some(&16i32.to_value()));
    low.add_setter(&root, "homogeneous", Some(&true.to_value()));
    low.add_setter(&root, "margin-bottom", Some(&8i32.to_value()));
    low.add_setter(&grid, "row-spacing", Some(&3i32.to_value()));
    if crate::ui::widgets::large_text() {
        // (All six rows of keys fit then.)
        low.add_setter(&grid, "css-classes", Some(&["prog-low"].to_value()));
    }
    low.add_setter(&clamp, "maximum-size", Some(&1100i32.to_value()));
    let mut key = grid.first_child();
    while let Some(k) = key {
        low.add_setter(&k, "height-request", Some(&30i32.to_value()));
        key = k.next_sibling();
    }
    bin.add_breakpoint(low);
    crate::ui::settings::sub_page(t("Programmer"), "tool-programmer", &bin)
}
