// SPDX-License-Identifier: GPL-3.0-only
//! The maths behind the work tools (WorkMath.kt): exact decimals, rounded only when shown.

use super::dec::{Dec, Round};

fn hundred() -> Dec {
    Dec::int(100)
}

fn pct(p: &Dec) -> Dec {
    p.div34(&hundred()).unwrap_or_else(Dec::zero)
}

pub struct Vat {
    pub excl: Dec,
    pub vat: Dec,
    pub incl: Dec,
}

/// [amount] with or without VAT at [rate] percent; None for a negative rate.
pub fn vat(amount: &Dec, rate: &Dec, amount_includes_vat: bool) -> Option<Vat> {
    if rate.signum() < 0 {
        return None;
    }
    let factor = Dec::one().add(&pct(rate));
    if amount_includes_vat {
        let excl = amount.div34(&factor)?;
        Some(Vat { vat: amount.sub(&excl), excl, incl: amount.clone() })
    } else {
        let incl = amount.mul_mc(&factor);
        Some(Vat { vat: incl.sub(amount), excl: amount.clone(), incl })
    }
}

pub struct Discount {
    pub final_price: Dec,
    pub saved: Dec,
    pub effective_percent: Dec,
}

/// [price] with [first] percent off, then [second] percent off what's left.
pub fn discount(price: &Dec, first: &Dec, second: &Dec) -> Discount {
    let after_first = price.mul_mc(&Dec::one().sub(&pct(first)));
    let final_price = after_first.mul_mc(&Dec::one().sub(&pct(second)));
    let saved = price.sub(&final_price);
    let eff = if price.is_zero() { Dec::zero() } else { saved.div34(price).unwrap_or_else(Dec::zero).mul(&hundred()) };
    Discount { final_price, saved, effective_percent: eff }
}

pub struct Margin {
    pub price: Dec,
    pub profit: Dec,
    pub margin_percent: Option<Dec>,
    pub markup_percent: Option<Dec>,
}

fn margin(cost: &Dec, price: Dec) -> Margin {
    let profit = price.sub(cost);
    let margin = if price.is_zero() { None } else { profit.div34(&price).map(|x| x.mul(&hundred())) };
    let markup = if cost.is_zero() { None } else { profit.div34(cost).map(|x| x.mul(&hundred())) };
    Margin { price, profit, margin_percent: margin, markup_percent: markup }
}

/// From what it cost and what it sells for.
pub fn margin_from_price(cost: &Dec, price: &Dec) -> Margin {
    margin(cost, price.clone())
}

/// The selling price that gives [margin_percent] of the price as profit; None for 100 % or more.
pub fn price_for_margin(cost: &Dec, margin_percent: &Dec) -> Option<Margin> {
    let keep = Dec::one().sub(&pct(margin_percent));
    if keep.signum() <= 0 {
        return None;
    }
    Some(margin(cost, cost.div34(&keep)?))
}

/// The selling price with [markup_percent] added on top of the cost.
pub fn price_for_markup(cost: &Dec, markup_percent: &Dec) -> Margin {
    margin(cost, cost.mul_mc(&Dec::one().add(&pct(markup_percent))))
}

pub struct Instalments {
    pub financed: Dec,
    pub monthly: Dec,
    pub total: Dec,
    pub interest: Dec,
}

/// The most months the loan tools take (50 years).
pub const MAX_LOAN_MONTHS: i64 = 600;

/// Paying [price] minus [down] over [months] at a nominal yearly rate (annuity). None for no
/// months, too many, a negative rate or more paid down than the price.
pub fn instalments(price: &Dec, down: &Dec, months: i64, yearly_rate: &Dec) -> Option<Instalments> {
    if months <= 0 || months > MAX_LOAN_MONTHS || yearly_rate.signum() < 0 {
        return None;
    }
    let financed = price.sub(down);
    if financed.signum() < 0 {
        return None;
    }
    let n = Dec::int(months);
    let monthly = annuity(&financed, &yearly_rate.div34(&Dec::int(1200))?, months)?;
    let total = monthly.mul_mc(&n).add(down);
    let interest = total.sub(price);
    Some(Instalments { financed, monthly, total, interest })
}

/// P·r / (1 − (1 + r)^−n); a rate so small that (1 + r)^−n rounds to exactly 1 counts as no interest.
fn annuity(principal: &Dec, r: &Dec, months: i64) -> Option<Dec> {
    let n = Dec::int(months);
    if r.is_zero() {
        return principal.div34(&n);
    }
    let denominator = Dec::one().sub(&Dec::one().add(r).pow(-months, 34)?);
    if denominator.is_zero() {
        return principal.div34(&n);
    }
    principal.mul_mc(r).div34(&denominator)
}

/// [p] percent of [x].
pub fn percent_of(p: &Dec, x: &Dec) -> Dec {
    x.mul_mc(&pct(p))
}

/// What percent [part] is of [whole]; None when [whole] is zero.
pub fn what_percent(part: &Dec, whole: &Dec) -> Option<Dec> {
    part.div34(whole).map(|x| x.mul(&hundred()))
}

/// Change from [from] to [to] in percent; None when [from] is zero.
pub fn change(from: &Dec, to: &Dec) -> Option<Dec> {
    to.sub(from).div34(&from.abs()).map(|x| x.mul(&hundred()))
}

pub struct Tip {
    pub tip: Dec,
    pub total: Dec,
    /// The exact share (the Android app keeps it too; the screen shows the rounded one).
    #[allow(dead_code)]
    pub per_person: Dec,
    pub per_person_rounded: Dec,
    pub paid_rounded: Dec,
}

/// A bill with [tip_percent] tip, shared by [people]; each share rounded up to the cent.
pub fn tip(bill: &Dec, tip_percent: &Dec, people: i64) -> Option<Tip> {
    if people < 1 {
        return None;
    }
    let tip = bill.mul_mc(&pct(tip_percent));
    let total = bill.add_mc(&tip);
    let n = Dec::int(people);
    let per = total.div34(&n)?;
    let per_rounded = per.set_scale(2, Round::Ceiling);
    let paid = per_rounded.mul(&n);
    Some(Tip { tip, total, per_person: per, per_person_rounded: per_rounded, paid_rounded: paid })
}

// ---------- Dates ----------

/// A calendar day as days since 1970-01-01.
pub type Day = i64;

/// (year, month 1–12, day) → days since 1970-01-01 (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> Day {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: Day) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn month_length(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 }
        }
    }
}

/// 1 = Monday … 7 = Sunday.
pub fn weekday(z: Day) -> u32 {
    ((z + 3).rem_euclid(7) + 1) as u32
}

fn plus_months(z: Day, months: i64) -> Day {
    let (y, m, d) = civil_from_days(z);
    let total = y * 12 + (m as i64 - 1) + months;
    let (ny, nm) = (total.div_euclid(12), (total.rem_euclid(12) + 1) as u32);
    days_from_civil(ny, nm, d.min(month_length(ny, nm)))
}

pub struct DateDiff {
    pub days: i64,
    pub weeks: i64,
    pub week_days: i64,
    pub years: i64,
    pub months: i64,
    pub period_days: i64,
    pub workdays: i64,
}

/// From [from] to [to]: days (negative when [to] is earlier), whole weeks and days over, a calendar
/// period (like java.time.Period), and the workdays (Mon–Fri) from the earlier date up to, but not
/// including, the later one.
pub fn date_diff(from: Day, to: Day) -> DateDiff {
    let days = to - from;
    let (start, end) = if days >= 0 { (from, to) } else { (to, from) };
    let span = days.abs();
    let mut workdays = (span / 7) * 5;
    let mut dd = start + (span / 7) * 7;
    while dd < end {
        if weekday(dd) <= 5 {
            workdays += 1;
        }
        dd += 1;
    }
    // Period.between(start, end)
    let (sy, sm, sd) = civil_from_days(start);
    let (ey, em, ed) = civil_from_days(end);
    let mut total_months = (ey * 12 + em as i64) - (sy * 12 + sm as i64);
    let mut pdays = ed as i64 - sd as i64;
    if total_months > 0 && pdays < 0 {
        total_months -= 1;
        pdays = end - plus_months(start, total_months);
    }
    DateDiff { days, weeks: span / 7, week_days: span % 7, years: total_months / 12, months: total_months % 12, period_days: pdays, workdays }
}

/// Today in the phone's time zone.
pub fn today() -> Day {
    let now = gtk::glib::DateTime::now_local().ok();
    match now {
        Some(n) => days_from_civil(n.year() as i64, n.month() as u32, n.day_of_month() as u32),
        None => 0,
    }
}

// ---------- Loan table ----------

pub struct LoanRow {
    pub month: i64,
    pub payment: Dec,
    pub interest: Dec,
    pub principal: Dec,
    pub balance: Dec,
}

pub struct Loan {
    pub payment: Dec,
    pub rows: Vec<LoanRow>,
    pub total_paid: Dec,
    pub total_interest: Dec,
}

/// A loan of [amount] paid back over [months] with fixed monthly payments, worked out in cents like
/// a bank statement: the payment and each month's interest are rounded to the cent, and the last
/// payment takes whatever is left so the balance ends at exactly zero.
pub fn loan(amount: &Dec, yearly_rate: &Dec, months: i64) -> Option<Loan> {
    if !(1..=MAX_LOAN_MONTHS).contains(&months) || amount.signum() < 0 || yearly_rate.signum() < 0 {
        return None;
    }
    let principal = amount.set_scale(2, Round::HalfUp);
    let r = yearly_rate.div34(&Dec::int(1200))?;
    let payment = annuity(&principal, &r, months)?.set_scale(2, Round::HalfUp);
    let mut rows = Vec::with_capacity(months as usize);
    let mut balance = principal.clone();
    let mut paid = Dec::zero();
    let mut interest_total = Dec::zero();
    for m in 1..=months {
        let interest = balance.mul_mc(&r).set_scale(2, Round::HalfUp);
        let mut to_principal = payment.sub(&interest);
        if m == months || to_principal.cmp(&balance) == std::cmp::Ordering::Greater {
            to_principal = balance.clone();
        }
        let pay = to_principal.add(&interest);
        balance = balance.sub(&to_principal);
        paid = paid.add(&pay);
        interest_total = interest_total.add(&interest);
        rows.push(LoanRow { month: m, payment: pay, interest, principal: to_principal, balance: balance.clone() });
    }
    Some(Loan { payment, rows, total_paid: paid, total_interest: interest_total })
}

// ---------- Currency with your own rate ----------

/// [amount] at [rate] (one unit of the first currency is [rate] of the second).
pub fn convert(amount: &Dec, rate: &Dec) -> Dec {
    amount.mul_mc(rate)
}

/// The rate the other way round (1 ÷ rate); None for a zero rate.
pub fn inverse_rate(rate: &Dec) -> Option<Dec> {
    Dec::one().div34(rate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::dec::d;

    fn m2(x: &Dec) -> String {
        x.set_scale(2, Round::HalfUp).to_plain_string()
    }

    #[test]
    fn tools() {
        let v = vat(&d("100"), &d("21"), false).unwrap();
        assert_eq!(m2(&v.incl), "121.00");
        let v = vat(&d("121"), &d("21"), true).unwrap();
        assert_eq!(m2(&v.excl), "100.00");
        assert!(vat(&d("1"), &d("-1"), false).is_none());
        let dd = discount(&d("100"), &d("20"), &d("10"));
        assert_eq!(m2(&dd.final_price), "72.00");
        assert_eq!(m2(&dd.effective_percent), "28.00");
        let mm = price_for_margin(&d("60"), &d("40")).unwrap();
        assert_eq!(m2(&mm.price), "100.00");
        assert!(price_for_margin(&d("60"), &d("100")).is_none());
        let i = instalments(&d("1200"), &d("0"), 12, &d("0")).unwrap();
        assert_eq!(m2(&i.monthly), "100.00");
        let i = instalments(&d("10000"), &d("0"), 12, &d("12")).unwrap();
        assert_eq!(m2(&i.monthly), "888.49");
        let tp = tip(&d("100"), &d("10"), 3).unwrap();
        assert_eq!(tp.per_person_rounded.to_plain_string(), "36.67");
        assert_eq!(tp.paid_rounded.to_plain_string(), "110.01");
        let l = loan(&d("10000"), &d("12"), 12).unwrap();
        assert_eq!(l.payment.to_plain_string(), "888.49");
        assert_eq!(l.rows.last().unwrap().balance.to_plain_string(), "0.00");
        assert_eq!(l.rows[0].interest.to_plain_string(), "100.00");
        assert_eq!(m2(&change(&d("80"), &d("100")).unwrap()), "25.00");
        assert!(what_percent(&d("1"), &d("0")).is_none());
    }

    #[test]
    fn dates() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(weekday(days_from_civil(2026, 12, 14)), 1);
        let a = days_from_civil(2026, 1, 31);
        let b = days_from_civil(2026, 3, 1);
        let r = date_diff(a, b);
        assert_eq!((r.days, r.years, r.months, r.period_days), (29, 0, 1, 1));
        // Mon 5 Jan 2026 to Mon 12 Jan 2026: 5 workdays.
        let r = date_diff(days_from_civil(2026, 1, 5), days_from_civil(2026, 1, 12));
        assert_eq!(r.workdays, 5);
        let r = date_diff(days_from_civil(2026, 1, 12), days_from_civil(2026, 1, 5));
        assert_eq!((r.days, r.workdays), (-7, 5));
        let r = date_diff(days_from_civil(2020, 2, 29), days_from_civil(2026, 12, 14));
        assert_eq!((r.years, r.months, r.period_days), (6, 9, 15));
    }
}
