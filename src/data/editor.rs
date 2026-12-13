// SPDX-License-Identifier: GPL-3.0-only
//! What's on the calculator (Editor.kt): the typed keys, whether the line is a finished result
//! (the next digit starts a new sum), the last answer and the last error. Every change returns a
//! new state; nothing here touches the UI.

use std::collections::HashMap;

use super::dec::Dec;
use super::engine::{self as en, CalcError, CLOSE, MINUS, OPEN, PLUS, POINT};

#[derive(Clone, Debug)]
pub struct CalcState {
    pub tokens: Vec<String>,
    /// The line holds the result of "=": typing a digit starts over, an operator continues from it.
    pub evaluated: bool,
    /// The last result, for "Ans" and for continuing.
    pub ans: Dec,
    /// Set when "=" failed; cleared by the next key.
    pub error: Option<CalcError>,
    /// The sum the shown result came from, shown small above it after "=".
    pub previous: Vec<String>,
    /// Where the next key goes, as a position in [tokens]; None is the end of the line.
    pub cursor: Option<usize>,
}

impl Default for CalcState {
    fn default() -> Self {
        CalcState { tokens: vec![], evaluated: false, ans: Dec::zero(), error: None, previous: vec![], cursor: None }
    }
}

fn s(x: &str) -> String {
    x.to_string()
}

fn with(mut t: Vec<String>, more: &[&str]) -> Vec<String> {
    t.extend(more.iter().map(|x| s(x)));
    t
}

impl CalcState {
    fn last(&self) -> Option<&str> {
        self.tokens.last().map(|x| x.as_str())
    }

    fn open_brackets(&self) -> i64 {
        self.tokens.iter().filter(|t| *t == OPEN || en::is_function(t)).count() as i64 - self.tokens.iter().filter(|t| *t == CLOSE).count() as i64
    }

    fn with_tokens(&self, tokens: Vec<String>) -> CalcState {
        CalcState { tokens, ..self.clone() }
    }

    /// A new, empty line, keeping the last answer.
    fn fresh(&self) -> CalcState {
        CalcState { ans: self.ans.clone(), ..Default::default() }
    }

    /// The same line with any error cleared.
    fn cleared(&self) -> CalcState {
        if self.error.is_some() || !self.previous.is_empty() {
            CalcState { error: None, previous: vec![], ..self.clone() }
        } else {
            self.clone()
        }
    }

    /// Continuing from a result: the result's keys, ready for an operator.
    fn continued(&self) -> CalcState {
        CalcState { tokens: self.tokens.clone(), ans: self.ans.clone(), ..Default::default() }
    }

    fn number_run(t: &[String]) -> &[String] {
        let mut i = t.len();
        while i > 0 && en::is_number_part(&t[i - 1]) {
            i -= 1;
        }
        &t[i..]
    }

    /// A digit 0–9.
    pub fn digit(&self, dg: &str) -> CalcState {
        let base = if self.evaluated { self.fresh() } else { self.cleared() };
        // After ")", a constant or "!", a digit means multiply: (2+3)4 → (2+3)×4.
        let l = base.last().unwrap_or("");
        let t = if en::is_constant(l) || l == CLOSE || l == en::FACTORIAL || l == en::PERCENT { with(base.tokens.clone(), &[en::TIMES]) } else { base.tokens.clone() };
        // No leading zeros: "0" then "5" is "5", but "0." stays.
        let run = Self::number_run(&t);
        if run.len() == 1 && run[0] == "0" {
            let mut t2 = t.clone();
            t2.pop();
            return base.with_tokens(with(t2, &[dg]));
        }
        base.with_tokens(with(t, &[dg]))
    }

    /// The decimal separator.
    pub fn point(&self) -> CalcState {
        let base = if self.evaluated { self.fresh() } else { self.cleared() };
        let run = Self::number_run(&base.tokens);
        if run.iter().any(|x| x == POINT) {
            return base;
        }
        let t = if run.is_empty() {
            let pre = if en::ends_operand(base.last()) { with(base.tokens.clone(), &[en::TIMES]) } else { base.tokens.clone() };
            with(pre, &["0", POINT])
        } else {
            with(base.tokens.clone(), &[POINT])
        };
        base.with_tokens(t)
    }

    /// + − × ÷ ^. After a result, the sum continues from it.
    pub fn operator(&self, op: &str) -> CalcState {
        let base = if self.evaluated { self.continued() } else { self.cleared() };
        let l = base.last().map(|x| x.to_string());
        match l.as_deref() {
            None => {
                if op == MINUS { base.with_tokens(vec![s(MINUS)]) } else { base }
            }
            Some(l) if l == OPEN || en::is_function(l) => {
                if op == MINUS { base.with_tokens(with(base.tokens.clone(), &[MINUS])) } else { base }
            }
            Some(l) if en::is_binary(l) => {
                // "5 × −" makes a negative number; any other operator replaces the last one.
                if op == MINUS && l != MINUS && l != PLUS {
                    base.with_tokens(with(base.tokens.clone(), &[MINUS]))
                } else {
                    // Replacing also drops a "−" typed for a negative after × or ÷.
                    let mut t = base.tokens.clone();
                    t.pop();
                    if t.last().is_some_and(|x| en::is_binary(x)) {
                        t.pop();
                    }
                    if t.is_empty() {
                        base.with_tokens(if op == MINUS { vec![s(MINUS)] } else { vec![] })
                    } else {
                        base.with_tokens(with(t, &[op]))
                    }
                }
            }
            Some(l) if l == POINT => base.with_tokens(with(base.tokens.clone(), &["0", op])),
            _ => base.with_tokens(with(base.tokens.clone(), &[op])),
        }
    }

    /// π, e, Ans, M or a named value.
    pub fn constant(&self, c: &str) -> CalcState {
        let base = if self.evaluated { self.fresh() } else { self.cleared() };
        let t = if en::ends_operand(base.last()) { with(base.tokens.clone(), &[en::TIMES]) } else { base.tokens.clone() };
        base.with_tokens(with(t, &[c]))
    }

    /// sin(, ln(, √( ... After a result the function takes it: "= 9" then √ gives √(9.
    pub fn function(&self, f: &str) -> CalcState {
        if self.evaluated {
            let c = self.continued();
            let mut t = vec![s(f)];
            t.extend(c.tokens.iter().cloned());
            t.push(s(CLOSE));
            return c.with_tokens(t);
        }
        let base = self.cleared();
        let t = if en::ends_operand(base.last()) { with(base.tokens.clone(), &[en::TIMES]) } else { base.tokens.clone() };
        base.with_tokens(with(t, &[f]))
    }

    /// Opens a bracket, or closes one when that makes sense: the single "( )" key.
    pub fn bracket(&self) -> CalcState {
        let base = if self.evaluated { self.continued() } else { self.cleared() };
        let close = base.open_brackets() > 0 && en::ends_operand(base.last());
        if close { base.with_tokens(with(base.tokens.clone(), &[CLOSE])) } else { base.open() }
    }

    pub fn open(&self) -> CalcState {
        let base = if self.evaluated { self.fresh() } else { self.cleared() };
        let t = if en::ends_operand(base.last()) { with(base.tokens.clone(), &[en::TIMES]) } else { base.tokens.clone() };
        base.with_tokens(with(t, &[OPEN]))
    }

    pub fn close(&self) -> CalcState {
        let base = if self.evaluated { self.continued() } else { self.cleared() };
        if base.open_brackets() <= 0 || !en::ends_operand(base.last()) {
            return base;
        }
        base.with_tokens(with(base.tokens.clone(), &[CLOSE]))
    }

    /// % or ! after a number.
    pub fn postfix(&self, p: &str) -> CalcState {
        let base = if self.evaluated { self.continued() } else { self.cleared() };
        if !en::ends_operand(base.last()) || base.last() == Some(POINT) {
            return base;
        }
        base.with_tokens(with(base.tokens.clone(), &[p]))
    }

    /// ±: flips the sign of the number being typed (or of the result).
    pub fn negate(&self) -> CalcState {
        let base = if self.evaluated { self.continued() } else { self.cleared() };
        let t = &base.tokens;
        if t.is_empty() {
            return base.with_tokens(vec![s(MINUS)]);
        }
        // The operand at the end: a number, a constant, or a bracket group.
        let mut start = t.len();
        if t.last().unwrap() == CLOSE {
            let mut depth = 0i64;
            for i in (0..t.len()).rev() {
                if t[i] == CLOSE {
                    depth += 1;
                }
                if t[i] == OPEN || en::is_function(&t[i]) {
                    depth -= 1;
                }
                if depth == 0 {
                    start = i;
                    break;
                }
            }
        } else {
            while start > 0 && (en::is_number_part(&t[start - 1]) || en::is_postfix(&t[start - 1])) {
                start -= 1;
            }
            if start == t.len() && en::is_constant(t.last().unwrap()) {
                start -= 1;
            }
        }
        if start == t.len() {
            // Nothing to flip yet (the line ends in an operator): start a negative number.
            let l = t.last().unwrap();
            return if en::is_binary(l) && l != MINUS { base.with_tokens(with(t.clone(), &[MINUS])) } else { base };
        }
        let before = if start >= 1 { t.get(start - 1).map(|x| x.as_str()) } else { None };
        let before_that = if start >= 2 { t.get(start - 2).map(|x| x.as_str()) } else { None };
        let unary_minus = before == Some(MINUS) && before_that.is_none_or(|b| en::is_binary(b) || b == OPEN || en::is_function(b));
        let mut nt: Vec<String>;
        if unary_minus {
            nt = t[..start - 1].to_vec();
            nt.extend_from_slice(&t[start..]);
        } else if before == Some(PLUS) {
            nt = t[..start - 1].to_vec();
            nt.push(s(MINUS));
            nt.extend_from_slice(&t[start..]);
        } else if before == Some(MINUS) {
            nt = t[..start - 1].to_vec();
            nt.push(s(PLUS));
            nt.extend_from_slice(&t[start..]);
        } else {
            nt = t[..start].to_vec();
            nt.push(s(MINUS));
            nt.extend_from_slice(&t[start..]);
        }
        base.with_tokens(nt)
    }

    /// Removes the last key; after a result it edits the result.
    pub fn backspace(&self) -> CalcState {
        let mut t = self.tokens.clone();
        t.pop();
        CalcState { tokens: t, evaluated: false, error: None, previous: vec![], ..self.clone() }
    }

    /// AC: clears the line (the last answer stays for "Ans").
    pub fn clear(&self) -> CalcState {
        self.fresh()
    }

    /// Applies a key ([change]) at the cursor: to the part of the line before it, with the rest
    /// put back after it. Without a cursor it's simply [change] on the whole line.
    pub fn edit(&self, change: impl Fn(&CalcState) -> CalcState) -> CalcState {
        let Some(at) = self.cursor else { return change(self) };
        let at = at.min(self.tokens.len());
        let tail = self.tokens[at..].to_vec();
        let head = CalcState { tokens: self.tokens[..at].to_vec(), cursor: None, ..self.clone() };
        let r = change(&head);
        if r.evaluated {
            return r;
        }
        let pos = r.tokens.len();
        let mut tokens = r.tokens.clone();
        tokens.extend(tail.iter().cloned());
        CalcState { tokens, cursor: if tail.is_empty() { None } else { Some(pos) }, ..r }
    }

    /// Puts the cursor before the key at [position] (the end of the line for tokens.len() or more).
    /// A result becomes an editable line again, like after backspace.
    pub fn move_cursor(&self, position: usize) -> CalcState {
        let base = if self.evaluated { CalcState { tokens: self.tokens.clone(), ans: self.ans.clone(), ..Default::default() } } else { CalcState { error: None, previous: vec![], ..self.clone() } };
        let p = position.min(base.tokens.len());
        let cursor = if p >= base.tokens.len() { None } else { Some(p) };
        CalcState { cursor, ..base }
    }

    /// The number this line stands for right now (memory keys, saving a named value).
    pub fn current_value(&self, degrees: bool, values: &HashMap<String, Dec>) -> Option<Dec> {
        if self.evaluated {
            return Some(self.ans.clone());
        }
        if self.tokens.is_empty() {
            return None;
        }
        en::evaluate(&self.tokens, degrees, &self.ans, values).ok()
    }

    /// "=": the new state and the result when it worked.
    pub fn equals(&self, degrees: bool, values: &HashMap<String, Dec>) -> (CalcState, Option<Dec>) {
        if self.tokens.is_empty() || self.evaluated {
            return (self.clone(), None);
        }
        match en::evaluate(&self.tokens, degrees, &self.ans, values) {
            Ok(v) => (CalcState { tokens: en::tokens_of(&v), evaluated: true, ans: v.clone(), error: None, previous: self.tokens.clone(), cursor: None }, Some(v)),
            Err(e) => (CalcState { error: Some(e), ..self.clone() }, None),
        }
    }

    /// The live result under the line while typing, or None.
    pub fn preview(&self, degrees: bool, values: &HashMap<String, Dec>) -> Option<Dec> {
        if self.tokens.is_empty() || self.evaluated {
            return None;
        }
        // A lone number is its own result; no preview needed.
        if self.tokens.iter().all(|t| en::is_number_part(t) || t == MINUS) {
            return None;
        }
        if en::is_binary(self.tokens.last().unwrap()) {
            return None;
        }
        en::evaluate(&self.tokens, degrees, &self.ans, values).ok()
    }

    /// Puts a number in (from history): replaces a result, or is added to the sum.
    pub fn insert(&self, v: &Dec) -> CalcState {
        let base = if self.evaluated { self.fresh() } else { self.cleared() };
        let number = en::tokens_of(v);
        let t = if en::ends_operand(base.last()) { with(base.tokens.clone(), &[en::TIMES]) } else { base.tokens.clone() };
        // A negative number after an operator goes in brackets: 5 − (−3).
        let add: Vec<String> = if number.first().is_some_and(|x| x == MINUS) && !t.is_empty() {
            let mut a = vec![s(OPEN)];
            a.extend(number.iter().cloned());
            a.push(s(CLOSE));
            a
        } else {
            number.clone()
        };
        let ans = if number.len() == 1 && number[0] == en::ANS { v.clone() } else { base.ans.clone() };
        let mut tokens = t;
        tokens.extend(add);
        CalcState { tokens, ans, ..base }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::dec::d;
    use crate::data::engine::TIMES;

    fn keys(st: CalcState, ks: &str) -> CalcState {
        let mut st = st;
        for c in ks.chars() {
            st = match c {
                '0'..='9' => st.edit(|s| s.digit(&c.to_string())),
                '.' => st.edit(|s| s.point()),
                '+' => st.edit(|s| s.operator(PLUS)),
                '-' => st.edit(|s| s.operator(MINUS)),
                '*' => st.edit(|s| s.operator(TIMES)),
                '(' => st.edit(|s| s.bracket()),
                'n' => st.edit(|s| s.negate()),
                '=' => st.equals(true, &HashMap::new()).0,
                _ => st,
            };
        }
        st
    }

    #[test]
    fn typing() {
        let st = keys(CalcState::default(), "0512");
        assert_eq!(st.tokens.join(""), "512");
        let st = keys(CalcState::default(), "5*-3");
        assert_eq!(st.tokens.join(""), "5×−3");
        let st = keys(CalcState::default(), "5*-+3");
        assert_eq!(st.tokens.join(""), "5+3");
        let st = keys(CalcState::default(), "12+3=");
        assert!(st.evaluated);
        assert_eq!(st.tokens.join(""), "15");
        let st2 = keys(st.clone(), "4");
        assert_eq!(st2.tokens.join(""), "4");
        let st3 = keys(st, "+1=");
        assert_eq!(st3.tokens.join(""), "16");
        let st = keys(CalcState::default(), "12n");
        assert_eq!(st.tokens.join(""), "−12");
        let st = keys(st, "n");
        assert_eq!(st.tokens.join(""), "12");
        let st = keys(CalcState::default(), "3-4n");
        assert_eq!(st.tokens.join(""), "3+4");
        let st = keys(CalcState::default(), "(2+3(");
        assert_eq!(st.tokens.join(""), "(2+3)");
    }

    #[test]
    fn cursor() {
        let st = keys(CalcState::default(), "12+34");
        let st = st.move_cursor(1);
        let st = keys(st, "9");
        assert_eq!(st.tokens.join(""), "192+34");
        assert_eq!(st.cursor, Some(2));
        let st = st.edit(|s| s.backspace());
        assert_eq!(st.tokens.join(""), "12+34");
        assert_eq!(st.cursor, Some(1));
    }

    #[test]
    fn insert() {
        let st = keys(CalcState::default(), "5-");
        let st = st.insert(&d("-3"));
        assert_eq!(st.tokens.join(""), "5−(−3)");
        assert_eq!(st.equals(true, &HashMap::new()).1.unwrap().to_plain_string(), "8");
    }
}
