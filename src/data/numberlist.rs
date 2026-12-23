// SPDX-License-Identifier: GPL-3.0-only
//! A typed or pasted list of numbers and its statistics (NumberList.kt).

use super::dec::Dec;
use super::numfmt;

/// Longest text that is looked at.
pub const MAX_LENGTH: usize = 20_000;
/// Digits the statistics are worked out with (Java's DECIMAL128).
const PRECISION: u32 = 34;
/// Signs that may stand around a number.
const AROUND: &str = "€$£¥%()[]\"':,";

pub struct Parsed {
    pub numbers: Vec<Dec>,
    /// How many pieces weren't a number (words, headings).
    pub skipped: usize,
}

/// Numbers separated by spaces, new lines, tabs or semicolons. A comma right after a number
/// ("12, 15") separates too; inside a number a comma or a point is the decimal separator, as in
/// every other field. "1,2,3" is three numbers, "1,000,000" is one.
pub fn parse(text: &str) -> Parsed {
    let mut out = Parsed { numbers: vec![], skipped: 0 };
    // A no-break space groups thousands ("1\u{202F}234"): it belongs to the number.
    let text: String = text.chars().take(MAX_LENGTH).filter(|c| !matches!(c, '\u{202F}' | '\u{00A0}')).map(|c| if c == '\u{2212}' { '-' } else { c }).collect();
    for raw in text.split(|c: char| c.is_whitespace() || c == ';' || c == '|') {
        let piece = raw.trim_matches(|c| AROUND.contains(c)).trim_end_matches('.');
        if piece.is_empty() {
            continue;
        }
        let commas_separate = piece.matches(',').count() > 1 && !piece.contains('.') && !grouped(piece);
        for p in piece.split(|c| commas_separate && c == ',').filter(|p| !p.is_empty()) {
            match number(p) {
                Some(v) => out.numbers.push(v),
                None => out.skipped += 1,
            }
        }
    }
    out
}

/// "1,000,000" or "1.000": groups of three behind the same sign.
fn grouped(p: &str) -> bool {
    let p = p.strip_prefix('-').unwrap_or(p);
    [',', '.'].into_iter().any(|sep| {
        let mut parts = p.split(sep);
        let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        parts.next().is_some_and(|first| (1..=3).contains(&first.len()) && digits(first)) && p.contains(sep) && parts.all(|g| g.len() == 3 && digits(g))
    })
}

fn number(p: &str) -> Option<Dec> {
    let plain = p.strip_prefix('+').unwrap_or(p);
    let body = plain.strip_prefix('-').unwrap_or(plain);
    // Digits and separators only: "1e999999999" must not become a number that takes minutes to add up.
    if p.len() > 40 || !body.contains(|c: char| c.is_ascii_digit()) || !body.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') {
        return None;
    }
    if grouped(plain) && plain.matches([',', '.']).count() > 1 {
        return Dec::parse(&plain.replace([',', '.'], ""));
    }
    numfmt::parse(plain)
}

pub struct Stats {
    pub count: usize,
    pub sum: Dec,
    pub mean: Dec,
    pub median: Dec,
    pub lowest: Dec,
    pub highest: Dec,
    /// Of a sample (divided by n - 1); None for a single number.
    pub deviation_sample: Option<Dec>,
    /// Of everything (divided by n).
    pub deviation_all: Dec,
}

/// None for an empty list.
pub fn stats(numbers: &[Dec]) -> Option<Stats> {
    let n = numbers.len();
    let mut sorted = numbers.to_vec();
    sorted.sort_by(|a, b| a.cmp(b));
    let (lowest, highest) = (sorted.first()?.clone(), sorted.last()?.clone());
    let sum = numbers.iter().fold(Dec::zero(), |a, b| a.add(b));
    let mean = sum.div34(&Dec::int(n as i64))?;
    let median = if n % 2 == 1 { sorted[n / 2].clone() } else { sorted[n / 2 - 1].add(&sorted[n / 2]).div34(&Dec::int(2))? };
    let squares = numbers.iter().fold(Dec::zero(), |a, b| {
        let d = b.sub_mc(&mean);
        a.add_mc(&d.mul_mc(&d))
    });
    let deviation = |of: usize| squares.div34(&Dec::int(of as i64)).and_then(|v| v.sqrt(PRECISION));
    Some(Stats { count: n, mean, median, lowest, highest, deviation_sample: if n > 1 { deviation(n - 1) } else { None }, deviation_all: deviation(n)?, sum })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::dec::d;

    fn list(t: &str) -> Vec<String> {
        parse(t).numbers.iter().map(|v| v.to_plain_string()).collect()
    }

    #[test]
    fn separators() {
        assert_eq!(list("12, 15, 18,5"), ["12", "15", "18.5"]);
        assert_eq!(list("1\n2\r\n3\n"), ["1", "2", "3"]);
        assert_eq!(list("1,2,3"), ["1", "2", "3"]);
        assert_eq!(list("1,5;-2.25"), ["1.5", "-2.25"]);
        assert_eq!(list("7\t8"), ["7", "8"]);
        assert_eq!(list("\u{2212}4 +5"), ["-4", "5"]);
    }

    #[test]
    fn groups() {
        assert_eq!(list("1,000,000 1.234,5"), ["1000000", "1234.5"]);
        assert_eq!(list("1\u{202F}234,5"), ["1234.5"]);
        assert_eq!(list("€ 12.50 €3"), ["12.50", "3"]);
    }

    #[test]
    fn words_are_counted() {
        let p = parse("Total 12 kg 1e999999999");
        assert_eq!(p.numbers.len(), 1);
        assert_eq!(p.skipped, 3);
        assert!(parse("").numbers.is_empty() && parse(" ; , -").numbers.is_empty());
        // Letters of more than one byte right before the limit don't break it.
        assert_eq!(parse(&"é".repeat(MAX_LENGTH + 5)).skipped, 1);
    }

    #[test]
    fn statistics() {
        let s = stats(&parse("2 4 4 4 5 5 7 9").numbers).unwrap();
        assert_eq!(s.count, 8);
        for (got, want) in [(&s.sum, "40"), (&s.mean, "5"), (&s.median, "4.5"), (&s.deviation_all, "2"), (&s.lowest, "2"), (&s.highest, "9")] {
            assert!(got.eq_num(&d(want)), "{} is not {want}", got.to_plain_string());
        }
        assert!(s.deviation_sample.unwrap().to_plain_string().starts_with("2.1380899352"));
    }

    #[test]
    fn one_and_none() {
        assert!(stats(&[]).is_none());
        let s = stats(&[d("3.5")]).unwrap();
        assert!(s.deviation_sample.is_none() && s.deviation_all.is_zero() && s.median.eq_num(&d("3.5")));
    }
}
