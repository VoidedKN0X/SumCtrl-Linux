// SPDX-License-Identifier: GPL-3.0-only
//! The Android app's unit tests (app/src/test), ported one to one, so both apps agree.

use std::collections::HashMap;

use super::dec::{d, Dec, Round};
use super::editor::CalcState;
use super::engine::{self as en, CalcError};
use super::numfmt::NumFmt;
use super::programmer::{self as pg, ProgError, ProgState, Radix};
use super::{render, textexpr, workmath as wm};

fn eq(expected: &str, actual: &Dec) {
    assert!(d(expected).eq_num(actual), "{expected} != {actual}");
}

fn day(y: i64, m: u32, dd: u32) -> wm::Day {
    wm::days_from_civil(y, m, dd)
}

#[test]
fn work_math() {
    let t = wm::tip(&d("100"), &d("10"), 3).unwrap();
    eq("10", &t.tip);
    eq("110", &t.total);
    eq("36.67", &t.per_person_rounded);
    eq("110.01", &t.paid_rounded);
    assert!(wm::tip(&d("10"), &d("10"), 0).is_none());
    eq("0.33", &wm::tip(&d("0.30"), &d("10"), 1).unwrap().total);

    let r = wm::date_diff(day(2025, 11, 3), day(2025, 11, 17));
    assert_eq!((r.days, r.weeks, r.week_days, r.workdays), (14, 2, 0, 10));
    assert_eq!(wm::date_diff(day(2025, 11, 7), day(2025, 11, 10)).workdays, 1);
    let back = wm::date_diff(day(2025, 11, 17), day(2025, 11, 3));
    assert_eq!((back.days, back.workdays), (-14, 10));
    let leap = wm::date_diff(day(2024, 2, 29), day(2025, 3, 1));
    assert_eq!((leap.days, leap.years, leap.months, leap.period_days), (366, 1, 0, 1));

    let l = wm::loan(&d("10000"), &d("5"), 12).unwrap();
    eq("856.07", &l.payment);
    assert_eq!(l.rows.len(), 12);
    eq("0", &l.rows.last().unwrap().balance);
    eq("10000", &l.rows.iter().fold(Dec::zero(), |a, r| a.add(&r.principal)));
    eq(&l.total_paid.sub(&d("10000")).to_plain_string(), &l.total_interest);
    eq("41.67", &l.rows[0].interest);
    assert!(l.rows.iter().all(|r| r.payment.scale() == 2));

    let l = wm::loan(&d("100"), &Dec::zero(), 3).unwrap();
    eq("33.33", &l.payment);
    eq("33.34", &l.rows.last().unwrap().payment);
    eq("100", &l.total_paid);
    eq("0", &l.total_interest);
    assert!(wm::loan(&d("100"), &Dec::zero(), 0).is_none());
    assert!(wm::loan(&d("100"), &Dec::zero(), wm::MAX_LOAN_MONTHS + 1).is_none());

    eq("108.50", &wm::convert(&d("100"), &d("1.085")));
    eq("0.5", &wm::inverse_rate(&d("2")).unwrap());
    assert!(wm::inverse_rate(&Dec::zero()).is_none());

    assert!(wm::vat(&d("100"), &d("-100"), true).is_none());
    assert!(wm::vat(&d("100"), &d("-5"), false).is_none());
    let v = wm::vat(&d("121"), &d("21"), true).unwrap();
    eq("100", &v.excl);
    eq("21", &v.vat);
    eq("0", &wm::vat(&d("50"), &Dec::zero(), false).unwrap().vat);

    assert!(wm::instalments(&d("1000"), &Dec::zero(), 12, &d("-1200")).is_none());
    assert!(wm::instalments(&d("1000"), &Dec::zero(), 2, &d("-2400")).is_none());
    assert!(wm::instalments(&d("1000"), &Dec::zero(), 1_000_000_000, &d("5")).is_none());
    assert!(wm::instalments(&d("1000"), &Dec::zero(), wm::MAX_LOAN_MONTHS + 1, &Dec::zero()).is_none());
    assert!(wm::instalments(&d("1000"), &Dec::zero(), 0, &Dec::zero()).is_none());
    assert!(wm::instalments(&d("100"), &d("200"), 12, &Dec::zero()).is_none());
    eq("100", &wm::instalments(&d("1200"), &Dec::zero(), 12, &Dec::zero()).unwrap().monthly);
    eq("88.85", &wm::instalments(&d("1000"), &Dec::zero(), 12, &d("12")).unwrap().monthly.set_scale(2, Round::HalfUp));
    let tiny = d("1E-40");
    eq("100", &wm::instalments(&d("1200"), &Dec::zero(), 12, &tiny).unwrap().monthly);
    eq("100.00", &wm::loan(&d("1200"), &tiny, 12).unwrap().payment);
}

fn typed(keys: Vec<Box<dyn Fn(&CalcState) -> CalcState>>) -> CalcState {
    keys.into_iter().fold(CalcState::default(), |s, k| s.edit(|x| k(x)))
}
fn dg(x: &'static str) -> Box<dyn Fn(&CalcState) -> CalcState> {
    Box::new(move |s| s.digit(x))
}
fn op(x: &'static str) -> Box<dyn Fn(&CalcState) -> CalcState> {
    Box::new(move |s| s.operator(x))
}

#[test]
fn editor() {
    let none = HashMap::new();
    let s = typed(vec![dg("1"), dg("2"), op(en::PLUS), dg("3")]).move_cursor(1).edit(|s| s.digit("5"));
    assert_eq!(s.tokens, vec!["1", "5", "2", en::PLUS, "3"]);
    assert_eq!(s.cursor, Some(2));
    eq("155", &s.equals(true, &none).1.unwrap());

    let s = typed(vec![dg("1"), dg("2"), op(en::PLUS), dg("3")]).move_cursor(2).edit(|s| s.backspace());
    assert_eq!(s.tokens, vec!["1", en::PLUS, "3"]);
    assert_eq!(s.cursor, Some(1));

    assert_eq!(typed(vec![dg("1"), dg("2")]).move_cursor(2).cursor, None);
    assert_eq!(typed(vec![dg("1"), dg("2")]).move_cursor(99).cursor, None);

    let s = typed(vec![dg("2"), dg("3")]).move_cursor(0).edit(|s| s.digit("4")).edit(|s| s.operator(en::TIMES));
    assert_eq!(s.tokens, vec!["4", en::TIMES, "2", "3"]);
    eq("92", &s.equals(true, &none).1.unwrap());

    let (r, _) = typed(vec![dg("2"), op(en::PLUS), dg("3")]).equals(true, &none);
    let s = r.move_cursor(0);
    assert!(!s.evaluated);
    assert_eq!(s.tokens, vec!["5"]);
    assert_eq!(s.cursor, Some(0));

    let s = typed(vec![dg("1"), dg("2")]).move_cursor(1).clear();
    assert_eq!(s.cursor, None);
    assert!(s.tokens.is_empty());

    let values: HashMap<String, Dec> = [(en::MEMORY.to_string(), d("10")), ("rate".to_string(), d("0.21"))].into();
    let s = typed(vec![dg("2"), Box::new(|s| s.constant(en::MEMORY)), op(en::PLUS), Box::new(|s| s.constant(&en::variable_token("rate")))]);
    assert_eq!(s.tokens, vec!["2", en::TIMES, en::MEMORY, en::PLUS, "$rate"]);
    eq("20.21", &s.equals(true, &values).1.unwrap());

    let (r, v) = typed(vec![Box::new(|s| s.constant(&en::variable_token("gone")))]).equals(true, &none);
    assert!(v.is_none());
    assert_eq!(r.error, Some(CalcError::UnknownValue));

    eq("7", &typed(vec![dg("3"), op(en::PLUS), dg("4")]).current_value(true, &none).unwrap());
    assert!(typed(vec![dg("3"), op(en::PLUS)]).current_value(true, &none).is_none());
    assert!(CalcState::default().current_value(true, &none).is_none());

    let exact = d("1.23456789012345678901");
    let s = typed(vec![Box::new(|s| s.constant(&en::variable_token("x"))), op(en::TIMES), dg("1")]);
    eq("1.23456789012345678901", &s.equals(true, &[("x".to_string(), exact)].into()).1.unwrap());
}

fn pkeys(radix: Radix, s: &str) -> ProgState {
    let mut st = ProgState { radix, ..Default::default() };
    for k in s.split(' ').filter(|k| !k.is_empty()) {
        st = if pg::is_binary(k) {
            st.operator(k)
        } else if k == "NOT" {
            st.not()
        } else if k == "(" || k == ")" {
            st.bracket()
        } else {
            k.chars().fold(st, |a, c| a.digit(c))
        };
    }
    st
}

#[test]
fn programmer() {
    assert_eq!(pkeys(Radix::Hex, "1F + 1").finish().result, Some(0x20));
    assert_eq!(pkeys(Radix::Hex, "FF AND F").finish().result, Some(0x0F));
    assert_eq!(pkeys(Radix::Hex, "F0 OR F").finish().result, Some(0xFF));
    assert_eq!(pkeys(Radix::Hex, "FF XOR F").finish().result, Some(0xF0));
    assert_eq!(pkeys(Radix::Dec, "1 + 2 << 3").finish().result, Some(24));
    assert_eq!(pkeys(Radix::Dec, "6 AND 3 OR 8").finish().result, Some(10));
    assert_eq!(pkeys(Radix::Dec, "2 + 3 × 4").finish().result, Some(14));
    assert_eq!(pkeys(Radix::Hex, "7FFFFFFFFFFFFFFF + 1").finish().result, Some(i64::MIN));
    assert_eq!(pkeys(Radix::Hex, "FFFFFFFFFFFFFFFF").finish().result, Some(-1));
    assert_eq!(pkeys(Radix::Hex, "FFFFFFFFFFFFFFFFF").tokens, vec!["#FFFFFFFFFFFFFFFF"]);
    assert_eq!(pkeys(Radix::Bin, "1021").tokens, vec!["#101"]);
    assert_eq!(pkeys(Radix::Dec, "7 ÷ 2").finish().result, Some(3));
    assert_eq!(pkeys(Radix::Dec, "7 mod 2").finish().result, Some(1));
    assert_eq!(pkeys(Radix::Dec, "7 ÷ 0").finish().error, Some(ProgError::DivZero));
    assert_eq!(pkeys(Radix::Dec, "1 << 64").finish().error, Some(ProgError::Shift));
    assert_eq!(pkeys(Radix::Dec, "NOT 0").finish().result, Some(-1));
    assert_eq!(ProgState::default().digit('5').negate().finish().result, Some(-5));
    assert_eq!(pg::format(-5, Radix::Hex), "FFFF FFFF FFFF FFFB");
    assert_eq!(pg::format(-5, Radix::Dec), "-5");
    assert_eq!(pg::format(10, Radix::Bin), "1010");
    assert_eq!(pg::format(16, Radix::Bin), "1 0000");
    let s = pkeys(Radix::Dec, "255 + 1").with_radix(Radix::Hex);
    assert_eq!(s.tokens, vec!["#FF", pg::PLUS, "#1"]);
    assert_eq!(s.finish().result, Some(256));
    let s = pkeys(Radix::Hex, "AB").backspace();
    assert_eq!(s.tokens, vec!["#A"]);
    assert!(s.backspace().tokens.is_empty());
    assert_eq!(pkeys(Radix::Dec, "1 +").preview(), None);
    assert_eq!(pkeys(Radix::Dec, "1 + 2").preview(), Some(3));
    let r = pkeys(Radix::Dec, "2 − 5").finish();
    assert_eq!(r.result, Some(-3));
    assert_eq!(r.operator(pg::PLUS).digit('2').finish().result, Some(-1));
}

#[test]
fn text_expr() {
    let val = |s: &str| textexpr::parse(s).and_then(|t| en::evaluate(&t, true, &Dec::zero(), &HashMap::new()).ok());
    for (expected, text) in [("15.70", "12,50 + 3,20"), ("13.5", "3 x 4.5"), ("179.1", "€ 199 − 10%"), ("2.5", "10 / 4"), ("2.5", "10 : 4"), ("1000001", "1.000.000 + 1"), ("1234.5", "1.234,5"), ("1234.5", "1,234.5"), ("1235.5", "1 234,5 + 1"), ("20", "(2 + 3) * 4 ="), ("-3", "-3")] {
        eq(expected, &val(text).unwrap_or_else(|| panic!("{text}")));
    }
    assert!(textexpr::parse("hello").is_none());
    assert!(textexpr::parse("").is_none());
    assert!(textexpr::parse("+ -").is_none());
    assert!(textexpr::parse(&"1".repeat(textexpr::MAX_LENGTH + 1)).is_none());
    assert_eq!(textexpr::decimal_of("12,50 + 3,20"), Some(','));
    assert_eq!(textexpr::decimal_of("3 x 4.5"), Some('.'));
    assert_eq!(textexpr::decimal_of("1.000.000 + 1"), None);
    assert_eq!(textexpr::answer(&d("15.70"), ','), "15,7");
    assert_eq!(textexpr::answer(&d("-0.5"), '.'), "-0.5");
}

#[test]
fn render_lines() {
    let fmt = NumFmt { decimal: ',', group: Some(' '), currency: "€".into() };
    let tokens: Vec<String> = ["1", "2", "3", "4", en::PLUS, "5", en::POINT, "5"].iter().map(|s| s.to_string()).collect();
    let line = render::line(&tokens, &fmt);
    assert_eq!(line.text, "1 234 + 5,5");
    assert_eq!(line.offset_of(0), 0);
    assert_eq!(line.offset_of(1), 2);
    assert_eq!(line.offset_of(tokens.len()), line.text.chars().count());
    assert_eq!(line.position_at(2), 1);
    assert_eq!(line.position_at(line.text.chars().count()), tokens.len());
    let t2: Vec<String> = ["2", en::TIMES, "$rate"].iter().map(|s| s.to_string()).collect();
    assert_eq!(render::tokens(&t2, &fmt), "2 × rate");
    assert_eq!(render::tokens(&[en::MEMORY.to_string()], &fmt), "M");
}
