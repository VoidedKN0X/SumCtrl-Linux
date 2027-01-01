// SPDX-License-Identifier: GPL-3.0-only
//! The work tools (ToolsScreen.kt, ToolScreen.kt): VAT, discount, margin and markup,
//! instalments, percentages, tip and split, date difference, the loan table, currency with your
//! own rate, and the programmer keypad. Results update as you type.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;

use crate::data::dec::{Dec, Round};
use crate::data::numberlist;
use crate::data::numfmt::{self, NumFmt, CURRENCIES};
use crate::data::settings;
use crate::data::workmath::{self as wm, MAX_LOAN_MONTHS};
use crate::i18n::{f, plural, t};
use crate::ui::home::tab_title;
use crate::ui::util;
use crate::ui::widgets::*;
use crate::ui::window::Window;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Vat,
    Discount,
    Margin,
    Instalments,
    Percent,
    Statistics,
    Tip,
    Dates,
    Loan,
    Currency,
    Programmer,
}

impl Tool {
    pub const ALL: [Tool; 11] = [Tool::Vat, Tool::Discount, Tool::Margin, Tool::Instalments, Tool::Percent, Tool::Statistics, Tool::Tip, Tool::Dates, Tool::Loan, Tool::Currency, Tool::Programmer];
    pub fn id(self) -> &'static str {
        match self {
            Tool::Vat => "vat",
            Tool::Discount => "discount",
            Tool::Margin => "margin",
            Tool::Instalments => "instalments",
            Tool::Percent => "percent",
            Tool::Statistics => "statistics",
            Tool::Tip => "tip",
            Tool::Dates => "dates",
            Tool::Loan => "loan",
            Tool::Currency => "currency",
            Tool::Programmer => "programmer",
        }
    }
    pub fn of(id: &str) -> Tool {
        Tool::ALL.into_iter().find(|t| t.id() == id).unwrap_or(Tool::Vat)
    }
    pub fn title(self) -> &'static str {
        match self {
            Tool::Vat => t("VAT"),
            Tool::Discount => t("Discount"),
            Tool::Margin => t("Margin and markup"),
            Tool::Instalments => t("Instalments"),
            Tool::Percent => t("Percentages"),
            Tool::Statistics => t("Statistics"),
            Tool::Tip => t("Tip and split"),
            Tool::Dates => t("Date difference"),
            Tool::Loan => t("Loan table"),
            Tool::Currency => t("Currency"),
            Tool::Programmer => t("Programmer"),
        }
    }
    fn subtitle(self) -> &'static str {
        match self {
            Tool::Vat => t("Add or remove VAT: 21\u{a0}%, 12\u{a0}%, 6\u{a0}% or your own rate"),
            Tool::Discount => t("Sale price and what you save, with an extra discount on top"),
            Tool::Margin => t("Profit, margin and markup from cost and price"),
            Tool::Instalments => t("Monthly payment, total and interest for paying in parts"),
            Tool::Percent => t("X\u{a0}% of Y, what percent, and percentage change"),
            Tool::Statistics => t("Average, median, sum and spread of a list of numbers"),
            Tool::Tip => t("Add a tip and split the bill between people"),
            Tool::Dates => t("Days, weeks, months and workdays between two dates"),
            Tool::Loan => t("Monthly payment with interest and principal for every month"),
            Tool::Currency => t("Convert money with an exchange rate you type"),
            Tool::Programmer => t("Hex, decimal, octal and binary, with AND, OR, XOR and shifts"),
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Tool::Vat => "sumctrl-receipt-symbolic",
            Tool::Discount => "sumctrl-offer-symbolic",
            Tool::Margin => "sumctrl-trending-up-symbolic",
            Tool::Instalments => "sumctrl-calendar-symbolic",
            Tool::Percent => "sumctrl-percent-symbolic",
            Tool::Statistics => "sumctrl-bar-chart-symbolic",
            Tool::Tip => "sumctrl-restaurant-symbolic",
            Tool::Dates => "sumctrl-date-range-symbolic",
            Tool::Loan => "sumctrl-bank-symbolic",
            Tool::Currency => "sumctrl-payments-symbolic",
            Tool::Programmer => "sumctrl-code-symbolic",
        }
    }
}

pub fn view(win: &Window) -> gtk::Widget {
    let col = column();
    col.append(&tab_title(t("Tools")));
    let g = group(None, Some(t("Every tool works offline and uses exact decimal maths. Amounts are rounded to cents only when shown (the loan table works in cents, like a bank).")));
    for tool in Tool::ALL {
        let w = win.clone();
        g.add(&nav_row(tool.title(), Some(tool.subtitle()), Some(tool.icon()), move || open(&w, tool)));
    }
    col.append(&g);
    let sc = scrolled(&col);
    sc.add_css_class("tab-content");
    sc.upcast()
}

pub fn open(win: &Window, tool: Tool) {
    if tool == Tool::Programmer {
        win.push(&crate::ui::programmer::page(win));
        return;
    }
    let col = column();
    col.set_spacing(12);
    match tool {
        Tool::Vat => vat_tool(&col),
        Tool::Discount => discount_tool(&col),
        Tool::Margin => margin_tool(&col),
        Tool::Instalments => instalments_tool(&col),
        Tool::Percent => percent_tool(&col),
        Tool::Statistics => statistics_tool(&col),
        Tool::Tip => tip_tool(&col),
        Tool::Dates => dates_tool(win, &col),
        Tool::Loan => loan_tool(&col),
        Tool::Currency => currency_tool(win, &col),
        Tool::Programmer => {}
    }
    win.push(&crate::ui::settings::sub_page(tool.title(), &format!("tool-{}", tool.id()), &scrolled(&col)));
    // No field takes the focus (and the keyboard) by itself; tap one to type.
    let w = win.clone();
    gtk::glib::idle_add_local_once(move || gtk::prelude::GtkWindowExt::set_focus(w.widget(), gtk::Widget::NONE));
}

fn num(s: &str) -> Option<Dec> {
    numfmt::parse(s)
}

/// A field that may stay empty (then it's 0). None: what stands there is no number, so there's no result.
fn num_or_zero(s: &str) -> Option<Dec> {
    if s.trim().is_empty() { Some(Dec::zero()) } else { num(s) }
}

/// The text state of a form, and what recomputes its results.
#[derive(Clone, Default)]
struct Form {
    fields: Rc<RefCell<std::collections::HashMap<&'static str, String>>>,
    recompute: Rc<RefCell<Option<Rc<dyn Fn()>>>>,
}

impl Form {
    fn get(&self, k: &'static str) -> String {
        if let Some(v) = self.fields.borrow().get(k) {
            return v.clone();
        }
        // For checking on a device: SUMCTRL_FORM="amount=100,rate=6" fills fields when a tool opens.
        crate::hook!("SUMCTRL_FORM").ok().and_then(|f| f.split(',').find_map(|p| p.strip_prefix(&format!("{k}=")).map(|v| v.to_string()))).unwrap_or_default()
    }
    fn set(&self, k: &'static str, v: &str) {
        self.fields.borrow_mut().insert(k, v.to_string());
        self.run();
    }
    fn init(&self, k: &'static str, v: &str) {
        let test = crate::hook!("SUMCTRL_FORM").is_ok_and(|f| f.split(',').any(|p| p.starts_with(&format!("{k}="))));
        if !test {
            self.fields.borrow_mut().insert(k, v.to_string());
        }
    }
    fn run(&self) {
        let r = self.recompute.borrow().clone();
        if let Some(r) = r {
            r();
        }
    }
    /// [f] recomputes the results; it usually holds the form, so it's let go once [owner]'s
    /// screen is closed (release.rs), or every tool opened stayed in memory.
    fn on(&self, owner: &impl IsA<gtk::Widget>, f: impl Fn() + 'static) {
        self.recompute.replace(Some(Rc::new(f)));
        let r = self.recompute.clone();
        crate::ui::release::on_close(owner, move || drop(r.take()));
    }
    /// A number field bound to [k].
    fn input(&self, k: &'static str, title: &str, suffix: Option<&str>, decimals: bool, placeholder: Option<&str>) -> gtk::ListBox {
        let me = self.clone();
        number_input(title, &self.get(k), suffix, decimals, placeholder, move |v| me.set(k, &v))
    }
    /// Chips that fill field [k] (and follow what's typed there).
    fn chips(&self, k: &'static str, field: &gtk::ListBox, options: &[&str], with_percent: bool) -> gtk::ScrolledWindow {
        let opts: Vec<(String, String)> = options.iter().map(|o| (o.to_string(), if with_percent { format!("{o}\u{a0}%") } else { o.to_string() })).collect();
        let entry = entry_of(field);
        let cur = self.get(k);
        let (sc, set) = choice_chips(opts, Some(cur), move |v: String| {
            if let Some(e) = &entry {
                e.set_text(&v);
            }
        });
        // Keep the chips in step with the field.
        if let Some(e) = entry_of(field) {
            e.connect_changed(move |e| set(Some(e.text().to_string())));
        }
        sc
    }
}

fn results() -> gtk::Box {
    let b = ctrl_card(true);
    b.set_margin_top(4);
    b
}

fn note_text(text: &str) -> gtk::Label {
    field_note(text)
}

// ---------- VAT ----------

fn vat_tool(col: &gtk::Box) {
    let form = Form::default();
    let s = settings::load();
    let fmt = NumFmt::from(&s);
    form.init("amount", "");
    form.init("rate", &s.vat_rate);
    let includes = Rc::new(Cell::new(false));
    let amount = form.input("amount", t("Price without VAT"), Some(&fmt.currency), true, None);
    let (mode, _) = {
        let (inc, form2, amount2) = (includes.clone(), form.clone(), amount.clone());
        choice_chips(vec![(false, t("Add VAT").to_string()), (true, t("Remove VAT").to_string())], Some(false), move |v| {
            inc.set(v);
            if let Some(e) = entry_of(&amount2) {
                e.set_title(if v { t("Price with VAT") } else { t("Price without VAT") });
            }
            form2.run();
        })
    };
    col.append(&mode);
    col.append(&amount);
    col.append(&ctrl_label(t("VAT rate")));
    let rate = form.input("rate", t("Rate"), Some("%"), true, None);
    col.append(&form.chips("rate", &rate, &["21", "12", "6", "0"], true));
    col.append(&rate);
    let out = vbox(0);
    col.append(&out);
    col.append(&note_text(t("Belgium: 21\u{a0}% standard, 12\u{a0}% and 6\u{a0}% reduced. The rate you start with is set in Settings.")));
    let f2 = form.clone();
    form.on(col, move || {
        clear(&out);
        let fmt = NumFmt::current();
        let inc = includes.get();
        let (Some(a), Some(r)) = (num(&f2.get("amount")), num(&f2.get("rate"))) else { return };
        let Some(v) = wm::vat(&a, &r, inc) else { return };
        let res = results();
        res.append(&result_row(t("Without VAT"), &fmt.money(&v.excl), inc));
        res.append(&result_row(&f("VAT ({rate})", &[("rate", &fmt.percent(&r))]), &fmt.money(&v.vat), false));
        res.append(&result_row(t("With VAT"), &fmt.money(&v.incl), !inc));
        out.append(&res);
    });
    form.run();
}

// ---------- Discount ----------

fn discount_tool(col: &gtk::Box) {
    let form = Form::default();
    let fmt = NumFmt::current();
    col.append(&form.input("price", t("Price"), Some(&fmt.currency), true, None));
    let first = form.input("first", t("Discount"), Some("%"), true, None);
    col.append(&first);
    col.append(&form.chips("first", &first, &["5", "10", "15", "20", "25", "30", "50"], true));
    col.append(&form.input("second", t("Extra discount on top"), Some("%"), true, Some("0")));
    let out = vbox(0);
    col.append(&out);
    col.append(&note_text(t("An extra discount is taken off the already reduced price, so 20\u{a0}% + 10\u{a0}% is 28\u{a0}% off, not 30\u{a0}%.")));
    let f2 = form.clone();
    form.on(col, move || {
        clear(&out);
        let fmt = NumFmt::current();
        let Some(p) = num(&f2.get("price")) else { return };
        let Some(fst) = num_or_zero(&f2.get("first")) else { return };
        let Some(snd) = num_or_zero(&f2.get("second")) else { return };
        let d = wm::discount(&p, &fst, &snd);
        let res = results();
        res.append(&result_row(t("You pay"), &fmt.money(&d.final_price), true));
        res.append(&result_row(t("You save"), &fmt.money(&d.saved), false));
        if !snd.is_zero() {
            res.append(&result_row(t("Total discount"), &fmt.percent(&d.effective_percent), false));
        }
        out.append(&res);
    });
    form.run();
}

// ---------- Margin ----------

#[derive(Clone, Copy, PartialEq)]
enum MarginMode {
    Price,
    Margin,
    Markup,
}

fn margin_tool(col: &gtk::Box) {
    let form = Form::default();
    let fmt = NumFmt::current();
    let mode = Rc::new(Cell::new(MarginMode::Price));
    let second_holder = vbox(0);
    let build_second = {
        let (form, holder, mode) = (form.clone(), second_holder.clone(), mode.clone());
        Rc::new(move || {
            clear(&holder);
            let fmt = NumFmt::current();
            let w = match mode.get() {
                MarginMode::Price => form.input("second", t("Selling price"), Some(&fmt.currency), true, None),
                MarginMode::Margin => form.input("second", t("Margin"), Some("%"), true, None),
                MarginMode::Markup => form.input("second", t("Markup"), Some("%"), true, None),
            };
            holder.append(&w);
        })
    };
    let (chips, _) = {
        let (mode, b, form) = (mode.clone(), build_second.clone(), form.clone());
        choice_chips(
            vec![(MarginMode::Price, t("Cost and price").to_string()), (MarginMode::Margin, t("Target margin").to_string()), (MarginMode::Markup, t("Target markup").to_string())],
            Some(MarginMode::Price),
            move |m| {
                mode.set(m);
                b();
                form.run();
            },
        )
    };
    col.append(&chips);
    col.append(&form.input("cost", t("Cost"), Some(&fmt.currency), true, None));
    build_second();
    col.append(&second_holder);
    let out = vbox(0);
    col.append(&out);
    col.append(&note_text(t("Margin is profit as a part of the selling price; markup is profit as a part of the cost. Use the same basis (both with or both without VAT) for cost and price.")));
    let f2 = form.clone();
    form.on(col, move || {
        clear(&out);
        let fmt = NumFmt::current();
        let (Some(c), Some(x)) = (num(&f2.get("cost")), num(&f2.get("second"))) else { return };
        let m = match mode.get() {
            MarginMode::Price => Some(wm::margin_from_price(&c, &x)),
            MarginMode::Margin => wm::price_for_margin(&c, &x),
            MarginMode::Markup => Some(wm::price_for_markup(&c, &x)),
        };
        let Some(m) = m else {
            out.append(&note_text(t("A margin of 100\u{a0}% or more isn't possible: the profit can't be the whole price.")));
            return;
        };
        let res = results();
        res.append(&result_row(t("Selling price"), &fmt.money(&m.price), mode.get() != MarginMode::Price));
        res.append(&result_row(t("Profit"), &fmt.money(&m.profit), mode.get() == MarginMode::Price));
        res.append(&result_row(t("Margin"), &m.margin_percent.map(|p| fmt.percent(&p)).unwrap_or_else(|| "—".into()), false));
        res.append(&result_row(t("Markup"), &m.markup_percent.map(|p| fmt.percent(&p)).unwrap_or_else(|| "—".into()), false));
        out.append(&res);
    });
    form.run();
}

// ---------- Instalments ----------

fn instalments_tool(col: &gtk::Box) {
    let form = Form::default();
    let fmt = NumFmt::current();
    form.init("months", "12");
    form.init("rate", "0");
    col.append(&form.input("price", t("Price"), Some(&fmt.currency), true, None));
    col.append(&form.input("down", t("Down payment"), Some(&fmt.currency), true, Some("0")));
    let months = form.input("months", t("Months"), None, false, None);
    col.append(&months);
    col.append(&form.chips("months", &months, &["3", "6", "10", "12", "24", "36", "48"], false));
    col.append(&form.input("rate", t("Yearly interest rate"), Some("%"), true, None));
    let out = vbox(0);
    col.append(&out);
    col.append(&note_text(t("Fixed monthly payments with the yearly rate split over 12 months. 0\u{a0}% divides the amount evenly. A lender's offer can differ because of fees and how it rounds.")));
    let f2 = form.clone();
    form.on(col, move || {
        clear(&out);
        let fmt = NumFmt::current();
        let Some(p) = num(&f2.get("price")) else { return };
        let Ok(n) = f2.get("months").parse::<i64>() else { return };
        let Some(d) = num_or_zero(&f2.get("down")) else { return };
        let Some(r) = num_or_zero(&f2.get("rate")) else { return };
        let Some(i) = wm::instalments(&p, &d, n, &r) else {
            out.append(&note_text(&f("The down payment is more than the price, or the months or rate don't work: use 1 to {max} months and a rate that isn't negative.", &[("max", &MAX_LOAN_MONTHS)])));
            return;
        };
        let res = results();
        res.append(&result_row(&f("Per month ({n} payments)", &[("n", &n)]), &fmt.money(&i.monthly), true));
        res.append(&result_row(t("Paid in instalments"), &fmt.money(&i.financed), false));
        res.append(&result_row(t("Total paid"), &fmt.money(&i.total), false));
        res.append(&result_row(t("Interest"), &fmt.money(&i.interest), false));
        out.append(&res);
    });
    form.run();
}

// ---------- Percentages ----------

fn percent_card(form: &Form, title: &str, a: (&'static str, &str, Option<&str>), b: (&'static str, &str)) -> (gtk::Box, gtk::Label) {
    let card = ctrl_card(false);
    card.set_spacing(10);
    card.append(&ctrl_label(title));
    let row = hbox(10);
    row.set_homogeneous(true);
    // At large text the two fields stand below each other: side by side their names had room for three letters.
    crate::ui::fit::when_sized(&row, |r, width| {
        r.set_orientation(if large_text() && width < 600 { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal });
    });
    row.append(&form.input(a.0, a.1, a.2, true, None));
    row.append(&form.input(b.0, b.1, None, true, None));
    card.append(&row);
    let result = gtk::Label::builder().label("—").xalign(1.0).css_classes(["pct-result"]).build();
    card.append(&result);
    (card, result)
}

fn percent_tool(col: &gtk::Box) {
    let form = Form::default();
    let (c1, r1) = percent_card(&form, t("X\u{a0}% of Y"), ("a1", t("Percent"), Some("%")), ("b1", t("Of")));
    let (c2, r2) = percent_card(&form, t("X is what % of Y"), ("a2", t("Part"), None), ("b2", t("Whole")));
    let (c3, r3) = percent_card(&form, t("Change from X to Y"), ("a3", t("From"), None), ("b3", t("To")));
    col.append(&c1);
    col.append(&c2);
    col.append(&c3);
    let f2 = form.clone();
    form.on(col, move || {
        let fmt = NumFmt::current();
        let pair = |a: &'static str, b: &'static str| match (num(&f2.get(a)), num(&f2.get(b))) {
            (Some(x), Some(y)) => Some((x, y)),
            _ => None,
        };
        r1.set_label(&pair("a1", "b1").map(|(x, y)| fmt.number(&wm::percent_of(&x, &y))).unwrap_or_else(|| "—".into()));
        r2.set_label(&pair("a2", "b2").map(|(x, y)| wm::what_percent(&x, &y).map(|p| fmt.percent(&p)).unwrap_or_else(|| "—".into())).unwrap_or_else(|| "—".into()));
        r3.set_label(&pair("a3", "b3").map(|(x, y)| wm::change(&x, &y).map(|p| format!("{}{}", if p.signum() > 0 { "+" } else { "" }, fmt.percent(&p))).unwrap_or_else(|| "—".into())).unwrap_or_else(|| "—".into()));
    });
    form.run();
}

// ---------- Statistics ----------

fn statistics_tool(col: &gtk::Box) {
    col.append(&ctrl_label(t("Numbers")));
    // A text field with the full keyboard: a number pad has no Enter or space to separate them.
    let view = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).accepts_tab(false).input_hints(gtk::InputHints::NO_SPELLCHECK | gtk::InputHints::NO_EMOJI).top_margin(12).bottom_margin(12).left_margin(14).right_margin(14).build();
    view.add_css_class("number-list");
    view.update_property(&[gtk::accessible::Property::Label(t("Numbers"))]);
    let sc = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).min_content_height(112).max_content_height(260).propagate_natural_height(true).child(&view).css_classes(["number-list-frame"]).overflow(gtk::Overflow::Hidden).build();
    follows_width(&view);
    col.append(&sc);
    let buffer = view.buffer();
    let buttons = hbox(10);
    let paste = pill_button(t("Paste"), {
        let (view, buffer) = (view.downgrade(), buffer.clone());
        move || {
            let Some(view) = view.upgrade() else { return };
            let buffer = buffer.clone();
            view.clipboard().read_text_async(gtk::gio::Cancellable::NONE, move |r| {
                let Some(pasted) = r.ok().flatten().filter(|p| !p.trim().is_empty()) else { return };
                let now = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
                let all = if now.trim().is_empty() { pasted.to_string() } else { format!("{}\n{pasted}", now.trim_end()) };
                buffer.set_text(&all.chars().take(numberlist::MAX_LENGTH).collect::<String>());
            });
        }
    });
    buttons.append(&paste);
    let empty = pill_button(t("field|Clear"), {
        let buffer = buffer.clone();
        move || buffer.set_text("")
    });
    empty.add_css_class("quiet");
    buttons.append(&empty);
    col.append(&buttons);
    let out = vbox(12);
    col.append(&out);
    col.append(&note_text(t("Separate the numbers with spaces, new lines or semicolons. Nothing you type here is saved.")));
    let show = move |buffer: &gtk::TextBuffer| {
        clear(&out);
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        empty.set_visible(!text.is_empty());
        let list = numberlist::parse(&text);
        if list.skipped > 0 {
            out.append(&note_text(&plural(list.skipped as i64, "{n} part isn't a number and was skipped", "{n} parts aren't numbers and were skipped", &[])));
        }
        out.set_visible(list.skipped > 0 || !list.numbers.is_empty());
        let Some(s) = numberlist::stats(&list.numbers) else { return };
        let fmt = NumFmt::current();
        let res = results();
        res.append(&result_row(t("Average"), &fmt.number(&s.mean), true));
        res.append(&result_row(t("How many"), &fmt.number(&Dec::int(s.count as i64)), false));
        res.append(&result_row(t("total|Sum"), &fmt.result(&s.sum), false));
        res.append(&result_row(t("Median"), &fmt.number(&s.median), false));
        res.append(&result_row(t("Lowest"), &fmt.result(&s.lowest), false));
        res.append(&result_row(t("Highest"), &fmt.result(&s.highest), false));
        res.append(&result_row(t("Standard deviation (sample)"), &s.deviation_sample.map(|v| fmt.number(&v)).unwrap_or_else(|| "—".into()), false));
        res.append(&result_row(t("Standard deviation (everything)"), &fmt.number(&s.deviation_all), false));
        out.append(&res);
    };
    show(&buffer);
    buffer.connect_changed(show);
    // For checking on a device: SUMCTRL_FORM="list=1 2 3" fills the field.
    if let Some(text) = crate::hook!("SUMCTRL_FORM").ok().and_then(|f| f.strip_prefix("list=").map(str::to_string)) {
        buffer.set_text(&text);
    }
}

// ---------- Tip and split ----------

fn tip_tool(col: &gtk::Box) {
    let form = Form::default();
    let fmt = NumFmt::current();
    form.init("tip", "10");
    form.init("people", "2");
    col.append(&form.input("bill", t("Bill"), Some(&fmt.currency), true, None));
    let tip = form.input("tip", t("Tip"), Some("%"), true, None);
    col.append(&tip);
    col.append(&form.chips("tip", &tip, &["0", "5", "10", "12", "15", "20"], true));
    let people = form.input("people", t("People"), None, false, None);
    col.append(&people);
    col.append(&form.chips("people", &people, &["1", "2", "3", "4", "5", "6", "8"], false));
    let out = vbox(0);
    col.append(&out);
    col.append(&note_text(t("Each share is rounded up to the cent, so together you always cover the bill; the last line shows what that adds up to when it's a little more.")));
    let f2 = form.clone();
    form.on(col, move || {
        clear(&out);
        let fmt = NumFmt::current();
        let Some(b) = num(&f2.get("bill")) else { return };
        let Ok(n) = f2.get("people").parse::<i64>() else { return };
        let Some(p) = num_or_zero(&f2.get("tip")) else { return };
        let Some(tp) = wm::tip(&b, &p, n) else {
            out.append(&note_text(t("Split between at least 1 person.")));
            return;
        };
        let res = results();
        res.append(&result_row(t("Each pays"), &fmt.money(&tp.per_person_rounded), true));
        res.append(&result_row(t("Tip"), &fmt.money(&tp.tip), false));
        res.append(&result_row(t("Total with tip"), &fmt.money(&tp.total), false));
        if n > 1 && !tp.paid_rounded.eq_num(&tp.total.set_scale(2, Round::HalfUp)) {
            res.append(&result_row(&f("{n} people pay together", &[("n", &n)]), &fmt.money(&tp.paid_rounded), false));
        }
        out.append(&res);
    });
    form.run();
}

// ---------- Date difference ----------

fn days_text(n: i64) -> String {
    let s = plural(n.abs(), "{n} day", "{n} days", &[]);
    if n < 0 { s.replacen(&n.abs().to_string(), &n.to_string(), 1) } else { s }
}

fn pick_date(win: &Window, title: &str, day: wm::Day, on: impl Fn(wm::Day) + 'static) {
    let (y, m, d) = wm::civil_from_days(day);
    let Ok(day) = gtk::glib::DateTime::new(&gtk::glib::TimeZone::local(), y as i32, m as i32, d as i32, 12, 0, 0.0) else { return };
    let cal = super::month::Month::new(&day, super::util::format_date, [t("Previous year"), t("Previous month"), t("Next month"), t("Next year")], t("Today"));
    let dlg = adw::AlertDialog::new(Some(title), None);
    dlg.set_extra_child(Some(cal.widget()));
    dlg.add_responses(&[("cancel", t("Cancel")), ("ok", t("OK"))]);
    dlg.set_response_appearance("ok", adw::ResponseAppearance::Suggested);
    dlg.set_close_response("cancel");
    dlg.connect_response(None, move |_, r| {
        if r == "ok" {
            let dt = cal.date();
            on(wm::days_from_civil(dt.year() as i64, dt.month() as u32, dt.day_of_month() as u32));
        }
    });
    dlg.present(Some(win.widget()));
}

fn dates_tool(win: &Window, col: &gtk::Box) {
    let today = wm::today();
    let from = Rc::new(Cell::new(today));
    let to = Rc::new(Cell::new(today));
    let out = vbox(0);
    let labels: Rc<RefCell<Option<(gtk::Label, gtk::Label)>>> = Rc::new(RefCell::new(None));
    let update: Rc<dyn Fn()> = {
        let (from, to, out, labels) = (from.clone(), to.clone(), out.clone(), labels.clone());
        Rc::new(move || {
            if let Some((a, b)) = labels.borrow().as_ref() {
                a.set_label(&util::date_full(from.get()));
                b.set_label(&util::date_full(to.get()));
            }
            clear(&out);
            let d = wm::date_diff(from.get(), to.get());
            let res = results();
            res.append(&result_row(t("Difference"), &days_text(d.days), true));
            res.append(&result_row(t("In weeks"), &format!("{} + {}", plural(d.weeks, "{n} week", "{n} weeks", &[]), days_text(d.week_days)), false));
            res.append(&result_row(t("In years, months and days"), &[plural(d.years, "{n} year", "{n} years", &[]), plural(d.months, "{n} month", "{n} months", &[]), days_text(d.period_days)].join(", "), false));
            res.append(&result_row(t("Workdays (Mon–Fri)"), &days_text(d.workdays), false));
            out.append(&res);
        })
    };
    let (fb, fl) = picker_field(t("date|From"), "", Some("sumctrl-calendar-symbolic"), {
        let (w, from, u) = (win.clone(), from.clone(), update.clone());
        move || {
            let (from, u) = (from.clone(), u.clone());
            pick_date(&w, t("date|From"), from.get(), move |d| {
                from.set(d);
                u();
            });
        }
    });
    let (tb, tl) = picker_field(t("date|To"), "", Some("sumctrl-calendar-symbolic"), {
        let (w, to, u) = (win.clone(), to.clone(), update.clone());
        move || {
            let (to, u) = (to.clone(), u.clone());
            pick_date(&w, t("date|To"), to.get(), move |d| {
                to.set(d);
                u();
            });
        }
    });
    labels.replace(Some((fl, tl)));
    col.append(&fb);
    col.append(&tb);
    let buttons = adw::WrapBox::builder().child_spacing(8).line_spacing(8).build();
    {
        let (from, u) = (from.clone(), update.clone());
        buttons.append(&pill_button(t("From today"), move || {
            from.set(wm::today());
            u();
        }));
    }
    {
        let (to, u) = (to.clone(), update.clone());
        buttons.append(&pill_button(t("To today"), move || {
            to.set(wm::today());
            u();
        }));
    }
    {
        let (from, to, u) = (from.clone(), to.clone(), update.clone());
        buttons.append(&pill_button(t("Swap dates"), move || {
            let a = from.get();
            from.set(to.get());
            to.set(a);
            u();
        }));
    }
    col.append(&buttons);
    col.append(&out);
    col.append(&note_text(t("Counts from the first date up to, but not including, the second. Workdays are Monday to Friday; public holidays aren't taken off.")));
    update();
}

// ---------- Loan table ----------

const LOAN_ROWS_FIRST: usize = 24;

/// `wide`: the most characters in each column.
fn loan_line(cells: &[String; 5], wide: &[usize; 5], header: bool) -> gtk::Box {
    // (Large amounts fill their column: more room, or two of them read as one number.)
    let r = hbox(if wide.iter().sum::<usize>() > 45 { 18 } else { 6 });
    r.add_css_class("loan-line");
    if header {
        r.add_css_class("header");
    }
    for (i, c) in cells.iter().enumerate() {
        r.append(&gtk::Label::builder().label(c).xalign(if i == 0 { 0.0 } else { 1.0 }).hexpand(i > 0).width_chars(wide[i] as i32).build());
    }
    r
}

fn loan_tool(col: &gtk::Box) {
    let form = Form::default();
    let fmt = NumFmt::current();
    form.init("months", "60");
    col.append(&form.input("amount", t("Amount borrowed"), Some(&fmt.currency), true, None));
    col.append(&form.input("rate", t("Yearly interest rate"), Some("%"), true, None));
    let months = form.input("months", t("Months"), None, false, None);
    col.append(&months);
    col.append(&form.chips("months", &months, &["12", "24", "36", "48", "60", "120", "240", "300"], false));
    let out = vbox(12);
    col.append(&out);
    col.append(&note_text(t("Fixed monthly payments with the yearly rate split over 12 months, worked out in cents like a bank statement: the payment and each month's interest are rounded to the cent, and the last payment is adjusted so nothing is left. A lender's offer can differ because of fees.")));
    let show_all = Rc::new(Cell::new(false));
    let f2 = form.clone();
    let rerun: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let rr = rerun.clone();
    let compute = Rc::new(move || {
        clear(&out);
        let fmt = NumFmt::current();
        let Some(a) = num(&f2.get("amount")) else { return };
        let Ok(n) = f2.get("months").parse::<i64>() else { return };
        let Some(r) = num_or_zero(&f2.get("rate")) else { return };
        let Some(loan) = wm::loan(&a, &r, n) else {
            out.append(&note_text(&f("Use 1 to {max} months, and an amount and rate that aren't negative.", &[("max", &MAX_LOAN_MONTHS)])));
            return;
        };
        let res = results();
        res.append(&result_row(&f("Per month ({n} payments)", &[("n", &n)]), &fmt.money(&loan.payment), true));
        res.append(&result_row(t("Total paid"), &fmt.money(&loan.total_paid), false));
        res.append(&result_row(t("Interest"), &fmt.money(&loan.total_interest), false));
        out.append(&res);
        out.append(&ctrl_label(t("Month by month")));
        let table = ctrl_card(true);
        let money = |v: &Dec| fmt.grouped(&v.to_plain_string());
        let mut lines = vec![[t("#"), t("Payment"), t("Interest"), t("Principal"), t("Left")].map(str::to_string)];
        let all = show_all.get();
        for row in loan.rows.iter().take(if all { usize::MAX } else { LOAN_ROWS_FIRST }) {
            lines.push([row.month.to_string(), money(&row.payment), money(&row.interest), money(&row.principal), money(&row.balance)]);
        }
        let mut wide = [3, 6, 6, 6, 6];
        for l in &lines {
            for (w, c) in wide.iter_mut().zip(l) {
                *w = (*w).max(c.chars().count());
            }
        }
        for (i, l) in lines.iter().enumerate() {
            table.append(&loan_line(l, &wide, i == 0));
        }
        // (Large amounts at a large text size: the table goes sideways, instead of the page getting wider than the screen.)
        let sideways = gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).child(&table).build();
        out.append(&sideways);
        if !all && loan.rows.len() > LOAN_ROWS_FIRST {
            let (sa, rr) = (show_all.clone(), rr.clone());
            out.append(&pill_button(&f("Show all {n} months", &[("n", &loan.rows.len())]), move || {
                sa.set(true);
                if let Some(r) = rr.borrow().clone() {
                    r();
                }
            }));
        }
    });
    rerun.replace(Some(compute.clone()));
    let rc = rerun.clone();
    crate::ui::release::on_close(col, move || drop(rc.take()));
    form.on(col, move || compute());
    form.run();
}

// ---------- Currency with your own rate ----------

fn currency_tool(win: &Window, col: &gtk::Box) {
    let form = Form::default();
    let s = settings::load();
    form.init("rate", &s.fx_rate);
    let out = vbox(0);
    let holder = vbox(12);
    col.append(&holder);
    col.append(&out);
    col.append(&note_text(t("SumCtrl is offline, so it never looks up rates: type the rate from your bank or a receipt. It's kept for next time.")));
    // Rebuilt when the currencies change (the labels and suffixes follow them).
    let build: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let b2 = build.clone();
    let (w, form2, holder2) = (win.clone(), form.clone(), holder.clone());
    let builder: Rc<dyn Fn()> = Rc::new(move || {
        clear(&holder2);
        let s = settings::load();
        let mut codes: Vec<String> = CURRENCIES.iter().map(|c| c.to_string()).collect();
        for c in [&s.fx_from, &s.fx_to] {
            if !codes.contains(c) {
                codes.push(c.clone());
            }
        }
        let options: Vec<(String, String)> = codes.iter().map(|c| (c.clone(), numfmt::currency_label(c))).collect();
        for (which_from, title) in [(true, t("From")), (false, t("To"))] {
            let cur = if which_from { s.fx_from.clone() } else { s.fx_to.clone() };
            let (w2, opts, b3) = (w.clone(), options.clone(), b2.clone());
            let (btn, _) = picker_field(title, &numfmt::currency_label(&cur), None, move || {
                let b4 = b3.clone();
                choice_sheet(w2.widget(), title, opts.clone(), Some(cur.clone()), move |code: String| {
                    settings::update(|s| if which_from { s.fx_from = code.clone() } else { s.fx_to = code.clone() });
                    if let Some(b) = b4.borrow().clone() {
                        b();
                    }
                });
            });
            holder2.append(&btn);
        }
        // The rate is saved as you type it, so it's still there next time.
        let rate = number_input(&f("Rate: 1 {from} in {to}", &[("from", &s.fx_from), ("to", &s.fx_to)]), &form2.get("rate"), Some(&s.fx_to), true, None, {
            let form3 = form2.clone();
            move |r| {
                settings::update(|s| s.fx_rate = r.clone());
                form3.set("rate", &r);
            }
        });
        holder2.append(&rate);
        holder2.append(&form2.input("amount", t("Amount"), Some(&s.fx_from), true, None));
        let (form3, b3) = (form2.clone(), b2.clone());
        holder2.append(&pill_button(t("Swap currencies"), move || {
            // The other way round: the rate becomes 1 ÷ rate (10 significant digits).
            let inverse = num(&form3.get("rate")).and_then(|r| wm::inverse_rate(&r)).map(|i| i.round(10, Round::HalfEven).strip_trailing_zeros().to_plain_string());
            if let Some(i) = inverse {
                form3.init("rate", &i);
            }
            let new_rate = form3.get("rate");
            settings::update(|s| {
                std::mem::swap(&mut s.fx_from, &mut s.fx_to);
                s.fx_rate = new_rate.clone();
            });
            if let Some(b) = b3.borrow().clone() {
                b();
            }
        }));
        form2.run();
    });
    build.replace(Some(builder.clone()));
    let bc = build.clone();
    crate::ui::release::on_close(col, move || drop(bc.take()));
    let f2 = form.clone();
    form.on(col, move || {
        clear(&out);
        let s = settings::load();
        let fmt = NumFmt::from(&s);
        let Some(r) = num(&f2.get("rate")) else { return };
        let res = results();
        if let Some(a) = num(&f2.get("amount")) {
            res.append(&result_row(&format!("{} {}", fmt.number(&a), s.fx_from), &format!("{} {}", fmt.number(&wm::convert(&a, &r)), s.fx_to), true));
        }
        res.append(&result_row(&format!("1 {}", s.fx_from), &format!("{} {}", fmt.number(&r), s.fx_to), false));
        if let Some(inv) = wm::inverse_rate(&r) {
            res.append(&result_row(&format!("1 {}", s.fx_to), &format!("{} {}", fmt.number_sig(&inv, 8), s.fx_from), false));
        }
        out.append(&res);
    });
    builder();
}
