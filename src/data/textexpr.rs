// SPDX-License-Identifier: GPL-3.0-only
//! Turns a piece of selected or copied text ("12,50 + 3,20", "3 x 4.5", "€ 199 − 10%") into
//! calculator keys, for "Calculate" (TextExpr.kt).
//!
//! Numbers: a comma or a point is the decimal separator; when both appear, the last one is, and
//! the same separator more than once is thousands grouping ("1.000.000"). Spaces and currency signs
//! are skipped. "*", "x" and "·" multiply, "/" and ":" divide, "-" and "–" subtract.

use super::dec::Dec;
use super::engine as en;
use super::numfmt;

/// Longest text that is looked at; anything longer isn't a sum someone selected.
pub const MAX_LENGTH: usize = 500;

const SKIP: [char; 12] = [' ', '\u{00A0}', '\u{202F}', '\u{2009}', '\t', '\n', '\r', '€', '$', '£', '¥', '='];

fn is_group_space(c: char) -> bool {
    c == ' ' || c == '\u{00A0}' || c == '\u{202F}'
}

/// The keys for [text], or None when it isn't a sum SumCtrl can read.
pub fn parse(text: &str) -> Option<Vec<String>> {
    if text.chars().count() > MAX_LENGTH {
        return None;
    }
    let trimmed = text.trim();
    let s: Vec<char> = trimmed.strip_suffix('=').unwrap_or(trimmed).trim().chars().collect();
    if s.is_empty() {
        return None;
    }
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    let digit_at = |k: usize| s.get(k).is_some_and(|c| c.is_ascii_digit());
    while i < s.len() {
        let c = s[i];
        if SKIP.contains(&c) {
            i += 1;
        } else if c.is_ascii_digit() || ((c == ',' || c == '.') && digit_at(i + 1)) {
            let start = i;
            while i < s.len() && (s[i].is_ascii_digit() || s[i] == ',' || s[i] == '.' || (is_group_space(s[i]) && digit_at(i + 1) && grouped_space(&s, start, i))) {
                i += 1;
            }
            let run: String = s[start..i].iter().filter(|c| c.is_ascii_digit() || **c == ',' || **c == '.').collect();
            let v = number(&run)?;
            if en::ends_operand(out.last().map(|x| x.as_str())) {
                out.push(en::TIMES.into());
            }
            out.extend(v.to_plain_string().chars().map(|c| c.to_string()));
        } else {
            let tok = match c {
                '+' => en::PLUS,
                '-' | '−' | '–' => en::MINUS,
                '*' | '×' | 'x' | 'X' | '·' => en::TIMES,
                '/' | '÷' | ':' => en::DIVIDE,
                '^' => en::POWER,
                '(' | '[' => en::OPEN,
                ')' | ']' => en::CLOSE,
                '%' => en::PERCENT,
                '√' => "√(",
                'π' => en::PI,
                _ => return None,
            };
            out.push(tok.into());
            i += 1;
        }
    }
    if out.is_empty() || !out.iter().any(|t| en::is_digit(t) || t == en::PI) {
        return None;
    }
    Some(out)
}

/// A space inside a number only counts when what came before it in the run looks like a digit group.
fn grouped_space(s: &[char], start: usize, at: usize) -> bool {
    let before: String = s[start..at].iter().collect();
    if before.contains([',', '.']) {
        return false;
    }
    let last_group = before.rsplit(is_group_space).next().unwrap_or("");
    let next = s[at + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
    (1..=3).contains(&last_group.chars().count()) && next == 3
}

fn number(run: &str) -> Option<Dec> {
    let commas = run.matches(',').count();
    let points = run.matches('.').count();
    // "1.000.000" or "1,000,000": one separator used more than once is grouping.
    if (commas > 1 && points == 0) || (points > 1 && commas == 0) {
        return Dec::parse(&run.replace([',', '.'], ""));
    }
    numfmt::parse(run)
}

/// The decimal separator the text itself uses (for the answer), or None when it shows none.
pub fn decimal_of(text: &str) -> Option<char> {
    // Each number on its own: "12,50 + 3,20" uses a comma, "1.000.000" has no decimal separator.
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == ',') {
            i += 1;
        }
        let run: String = chars[start..i].iter().collect();
        let run = run.trim_end_matches([',', '.']);
        let Some(last) = run.rfind([',', '.']) else { continue };
        let c = run.as_bytes()[last] as char;
        let other = if c == ',' { '.' } else { ',' };
        if run.matches(c).count() == 1 || run.contains(other) {
            return Some(c);
        }
    }
    None
}

/// The answer as plain text: no grouping, [decimal] as separator.
pub fn answer(v: &Dec, decimal: char) -> String {
    en::rounded(v).to_plain_string().replace('.', &decimal.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn calc(s: &str) -> Option<String> {
        let t = parse(s)?;
        en::evaluate(&t, true, &Dec::zero(), &HashMap::new()).ok().map(|v| answer(&v, decimal_of(s).unwrap_or('.')))
    }

    #[test]
    fn reads() {
        assert_eq!(calc("12,50 + 3,20").as_deref(), Some("15,7"));
        assert_eq!(calc("3 x 4.5").as_deref(), Some("13.5"));
        assert_eq!(calc("€ 199 − 10%").as_deref(), Some("179.1"));
        assert_eq!(calc("1.000.000 / 4").as_deref(), Some("250000"));
        assert_eq!(calc("1.234,5 * 2").as_deref(), Some("2469"));
        assert_eq!(calc("1 234,5 + 1").as_deref(), Some("1235,5"));
        assert_eq!(calc("2(3+4) =").as_deref(), Some("14"));
        assert!(parse("hello").is_none());
        assert!(parse("+").is_none());
        assert_eq!(decimal_of("1.000.000"), None);
    }
}
