// SPDX-License-Identifier: GPL-3.0-only
//! The unit converter (ConvertScreen.kt): pick a category, type a value, pick the two units; the
//! swap button turns the result into the new input. Every unit of the category is listed too.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::data::numfmt::{self, NumFmt};
use crate::data::units::{self, Category, ConvUnit};
use crate::events::{self, Event};
use crate::i18n::{f, t};
use crate::ui::home::tab_title;
use crate::ui::widgets::*;
use crate::ui::window::Window;

struct State {
    category: &'static str,
    from: &'static str,
    to: &'static str,
    input: String,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State { category: "length", from: "cm", to: "in", input: "1".into() });
}

fn unit_text(u: &ConvUnit) -> String {
    format!("{} ({})", u.name, u.symbol)
}

/// The result without grouping and with a plain minus, for the input field and the clipboard.
fn plain(fmt: &NumFmt, v: &crate::data::dec::Dec) -> String {
    fmt.number(v).replace(numfmt::GROUP, "").replace('−', "-")
}

struct View {
    win: Window,
    entry: adw::EntryRow,
    suffix: gtk::Label,
    from_value: gtk::Label,
    to_value: gtk::Label,
    result: gtk::Label,
    all: gtk::Box,
    chips: RefCell<Vec<(&'static str, gtk::ToggleButton)>>,
}

impl View {
    fn category(&self) -> &'static Category {
        units::category(STATE.with(|s| s.borrow().category))
    }

    fn units(&self) -> (&'static ConvUnit, &'static ConvUnit) {
        let c = self.category();
        let (from, to) = STATE.with(|s| (s.borrow().from, s.borrow().to));
        (c.unit(from).unwrap_or(&c.units[0]), c.unit(to).unwrap_or(c.units.last().unwrap()))
    }

    fn update(self: &Rc<Self>) {
        let fmt = NumFmt::current();
        let cat = self.category();
        let (from, to) = self.units();
        let input = STATE.with(|s| s.borrow().input.clone());
        let value = numfmt::parse(&input);
        let result = value.as_ref().and_then(|v| cat.convert(v, from, to));
        self.suffix.set_label(from.symbol);
        self.from_value.set_label(&unit_text(from));
        self.to_value.set_label(&unit_text(to));
        let shown = match (&value, &result) {
            (None, _) => "—".to_string(),
            (Some(_), None) => t("No answer").to_string(),
            (Some(_), Some(r)) => fmt.number(r),
        };
        // The unit stays with its number (a no-break space), and the whole answer, unit included,
        // picks the text size: one line on a phone-wide card up to 23 characters.
        let text = if result.is_some() { format!("{shown}\u{a0}{}", to.symbol) } else { shown.clone() };
        self.result.set_label(&text);
        let n = text.chars().count();
        for (class, on) in [("long", (14..=18).contains(&n)), ("longer", n > 18)] {
            if on {
                self.result.add_css_class(class);
            } else {
                self.result.remove_css_class(class);
            }
        }
        // A long number gets smaller letters rather than a line end in the middle of it.
        if self.result.width() > 0 {
            word_fits(&self.result, self.result.width());
        }
        for (id, b) in self.chips.borrow().iter() {
            b.set_widget_name("quiet");
            b.set_active(*id == cat.id);
            b.set_widget_name("");
        }
        clear(&self.all);
        if let Some(v) = value {
            let g = group(Some(&f("{value} {unit} in every unit", &[("value", &if input.trim().is_empty() { "0".to_string() } else { input.clone() }), ("unit", &from.symbol)])), Some(t("Tap a unit to convert to it. Long-press the result to copy it.")));
            for u in cat.units.iter().filter(|u| u.id != from.id) {
                let r = row(u.name, None, None);
                let shown = cat.convert(&v, from, u).map(|x| fmt.number(&x)).unwrap_or_else(|| "—".into());
                // One line, the unit next to its number (the unit's name wraps instead).
                let number = format!("{shown}\u{a0}{}", u.symbol).replace(' ', "\u{a0}");
                // (Below the name at a large text size: beside it the page was wider than the screen.)
                if gtk::Settings::default().is_some_and(|s| s.gtk_xft_dpi() > 98304 * 5 / 4) {
                    r.set_subtitle(&gtk::glib::markup_escape_text(&number));
                } else {
                    r.add_suffix(&gtk::Label::builder().label(number).css_classes(["mono"]).xalign(1.0).build());
                }
                r.set_activatable(true);
                let (me, id) = (self.clone(), u.id);
                r.connect_activated(move |_| {
                    STATE.with(|s| s.borrow_mut().to = id);
                    me.update();
                });
                g.add(&r);
            }
            self.all.append(&g);
        }
    }

    fn pick(self: &Rc<Self>, which_from: bool) {
        let cat = self.category();
        let (from, to) = self.units();
        let options: Vec<(&'static str, String)> = cat.units.iter().map(|u| (u.id, unit_text(u))).collect();
        let me = self.clone();
        choice_sheet(self.win.widget(), if which_from { t("From") } else { t("To") }, options, Some(if which_from { from.id } else { to.id }), move |id| {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                if which_from { s.from = id } else { s.to = id }
            });
            me.update();
        });
    }
}

pub fn view(win: &Window) -> gtk::Widget {
    let col = column();
    col.append(&tab_title(t("Convert")));

    // Categories
    let chips_row = hbox(8);
    let chips_sc = gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).hscrollbar_policy(gtk::PolicyType::External).child(&chips_row).build();
    col.append(&chips_sc);

    let card = ctrl_card(false);
    card.set_spacing(8);
    card.append(&ctrl_label(t("From")));
    // For checking on a device: SUMCTRL_CONVERT=<value> starts the converter with that value;
    // SUMCTRL_CONVERT=<category>:<value>:<from>:<to> with that category and those units too.
    if let Ok(v) = crate::hook!("SUMCTRL_CONVERT") {
        let p: Vec<&str> = v.split(':').collect();
        match p.as_slice() {
            [cat, value, from, to] if units::all().iter().any(|c| c.id == *cat) => {
                let c = units::category(cat);
                if let (Some(f), Some(t2)) = (c.unit(from), c.unit(to)) {
                    STATE.with(|s| *s.borrow_mut() = State { category: c.id, from: f.id, to: t2.id, input: value.to_string() });
                }
            }
            _ => STATE.with(|s| s.borrow_mut().input = v),
        }
    }
    let input = STATE.with(|s| s.borrow().input.clone());
    let field = number_input_max("", &input, None, true, None, 24, |text| {
        STATE.with(|s| s.borrow_mut().input = text);
        refresh();
    });
    let entry = entry_of(&field).expect("entry");
    // The unit's symbol after the number.
    let suffix = gtk::Label::builder().css_classes(["mono", "dim-label"]).build();
    entry.add_suffix(&suffix);
    card.append(&field);
    let me_cell: Rc<RefCell<Option<Rc<View>>>> = Rc::new(RefCell::new(None));
    let (from_btn, from_value) = picker_field(t("Unit"), "", None, {
        let c = me_cell.clone();
        move || {
            if let Some(v) = c.borrow().clone() {
                v.pick(true);
            }
        }
    });
    card.append(&from_btn);

    let mid = hbox(10);
    mid.set_margin_top(10);
    mid.set_margin_bottom(10);
    let l1 = gtk::Box::builder().css_classes(["divider"]).hexpand(true).valign(gtk::Align::Center).build();
    let l2 = gtk::Box::builder().css_classes(["divider"]).hexpand(true).valign(gtk::Align::Center).build();
    mid.append(&l1);
    let swap = square_button("sumctrl-swap-vert-symbolic", t("Swap units"), {
        let c = me_cell.clone();
        move || {
            let Some(v) = c.borrow().clone() else { return };
            let fmt = NumFmt::current();
            let cat = v.category();
            let (from, to) = v.units();
            let input = STATE.with(|s| s.borrow().input.clone());
            let result = numfmt::parse(&input).and_then(|x| cat.convert(&x, from, to));
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.from = to.id;
                s.to = from.id;
            });
            // Keep the number on screen: the result becomes the new input.
            if let Some(r) = result {
                v.entry.set_text(&plain(&fmt, &r));
            }
            v.update();
        }
    });
    mid.append(&swap);
    mid.append(&l2);
    card.append(&mid);

    card.append(&ctrl_label(t("To")));
    let result = gtk::Label::builder().xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::Char).lines(2).ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["convert-result"]).margin_top(4).margin_bottom(4).build();
    card.append(&result);
    crate::ui::fit::when_sized(&result, |l, _| {
        let l = l.clone();
        gtk::glib::idle_add_local_once(move || word_fits(&l, l.width()));
    });
    let (to_btn, to_value) = picker_field(t("Unit"), "", None, {
        let c = me_cell.clone();
        move || {
            if let Some(v) = c.borrow().clone() {
                v.pick(false);
            }
        }
    });
    card.append(&to_btn);
    col.append(&card);

    let all = vbox(0);
    col.append(&all);

    let view = Rc::new(View { win: win.clone(), entry, suffix, from_value, to_value, result: result.clone(), all, chips: RefCell::new(vec![]) });
    me_cell.replace(Some(view.clone()));
    // Another text size in the phone's settings while the app is open: the numbers move below the names or back.
    if let Some(s) = gtk::Settings::default() {
        let v = Rc::downgrade(&view);
        s.connect_gtk_xft_dpi_notify(move |_| {
            if let Some(v) = v.upgrade() {
                v.update();
            }
        });
    }
    for cat in units::all() {
        let b = gtk::ToggleButton::builder().label(cat.name).css_classes(["cat-chip"]).build();
        let (me, id) = (view.clone(), cat.id);
        b.connect_clicked(move |b| {
            if b.widget_name() == "quiet" {
                return;
            }
            let c = units::category(id);
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                if s.category != id {
                    s.category = id;
                    s.from = c.default_from;
                    s.to = c.default_to;
                }
            });
            me.update();
        });
        chips_row.append(&b);
        view.chips.borrow_mut().push((cat.id, b));
    }
    // Long-press the result to copy it.
    let lp = gtk::GestureLongPress::new();
    {
        let v = view.clone();
        lp.connect_pressed(move |_, _, _| {
            crate::haptic::haptic(crate::app_id(), crate::haptic::FIRM);
            let fmt = NumFmt::current();
            let cat = v.category();
            let (from, to) = v.units();
            let input = STATE.with(|s| s.borrow().input.clone());
            if let Some(r) = numfmt::parse(&input).and_then(|x| cat.convert(&x, from, to)) {
                copy(&plain(&fmt, &r));
                v.win.toast(t("Copied to the clipboard"));
            }
        });
    }
    result.add_controller(lp);
    VIEW.with(|c| c.replace(Some(view.clone())));
    view.update();
    {
        let v = view.clone();
        events::on(Event::Settings, &col, move || v.update());
    }
    let sc = scrolled(&col);
    sc.add_css_class("tab-content");
    sc.upcast()
}

thread_local! {
    static VIEW: RefCell<Option<Rc<View>>> = const { RefCell::new(None) };
}

fn refresh() {
    if let Some(v) = VIEW.with(|c| c.borrow().clone()) {
        v.update();
    }
}
