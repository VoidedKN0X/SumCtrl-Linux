// SPDX-License-Identifier: GPL-3.0-only
//! Programmer mode (Programmer.kt): whole numbers in 64 bits (two's complement), typed in
//! hexadecimal, decimal, octal or binary. Arithmetic wraps around at 64 bits; division rounds
//! towards zero. A number token is "#" followed by its digits in the current base (always unsigned:
//! FFFFFFFFFFFFFFFF in hex is −1); every operator or bracket is its own token.

pub const PLUS: &str = "+";
pub const MINUS: &str = "−";
pub const TIMES: &str = "×";
pub const DIVIDE: &str = "÷";
pub const MOD: &str = "mod";
pub const AND: &str = "AND";
pub const OR: &str = "OR";
pub const XOR: &str = "XOR";
pub const NOT: &str = "NOT";
pub const SHL: &str = "<<";
pub const SHR: &str = ">>";
pub const OPEN: &str = "(";
pub const CLOSE: &str = ")";

pub const BINARY: [&str; 10] = [PLUS, MINUS, TIMES, DIVIDE, MOD, AND, OR, XOR, SHL, SHR];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Radix {
    Hex,
    Dec,
    Oct,
    Bin,
}

impl Radix {
    pub const ALL: [Radix; 4] = [Radix::Hex, Radix::Dec, Radix::Oct, Radix::Bin];
    pub fn radix(self) -> u32 {
        match self {
            Radix::Hex => 16,
            Radix::Dec => 10,
            Radix::Oct => 8,
            Radix::Bin => 2,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Radix::Hex => "HEX",
            Radix::Dec => "DEC",
            Radix::Oct => "OCT",
            Radix::Bin => "BIN",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProgError {
    Syntax,
    DivZero,
    Shift,
}

pub fn is_binary(t: &str) -> bool {
    BINARY.contains(&t)
}
pub fn is_number(t: Option<&str>) -> bool {
    t.is_some_and(|t| t.len() > 1 && t.starts_with('#'))
}
pub fn digits_of(t: &str) -> &str {
    &t[1..]
}
pub fn value_of(t: &str, radix: Radix) -> Option<i64> {
    u64::from_str_radix(digits_of(t), radix.radix()).ok().map(|v| v as i64)
}
pub fn token_of(v: i64, radix: Radix) -> String {
    format!("#{}", unsigned(v as u64, radix))
}
fn unsigned(v: u64, radix: Radix) -> String {
    match radix {
        Radix::Hex => format!("{v:X}"),
        Radix::Dec => format!("{v}"),
        Radix::Oct => format!("{v:o}"),
        Radix::Bin => format!("{v:b}"),
    }
}
pub fn digit_allowed(d: char, radix: Radix) -> bool {
    d.is_digit(radix.radix())
}

/// [v] as it's shown for [radix]: decimal signed, the others as the 64-bit pattern, grouped.
pub fn format(v: i64, radix: Radix) -> String {
    match radix {
        Radix::Dec => v.to_string(),
        Radix::Hex => group_from_right(&unsigned(v as u64, radix), 4),
        Radix::Oct => group_from_right(&unsigned(v as u64, radix), 3),
        Radix::Bin => group_from_right(&unsigned(v as u64, radix), 4),
    }
}

fn group_from_right(s: &str, size: usize) -> String {
    let n = s.len();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(size) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Works out [tokens] typed in [radix]. Missing closing brackets at the end are added.
pub fn evaluate(tokens: &[String], radix: Radix) -> Result<i64, ProgError> {
    if tokens.is_empty() {
        return Err(ProgError::Syntax);
    }
    let mut p = Parser { t: tokens, radix, i: 0, depth: 0 };
    let v = p.or()?;
    if p.i < tokens.len() {
        return Err(ProgError::Syntax);
    }
    Ok(v)
}

// Precedence, loosest first, as in C: | then ^ then & then shifts then + − then × ÷ mod then unary.
struct Parser<'a> {
    t: &'a [String],
    radix: Radix,
    i: usize,
    /// Nesting of brackets and signs: too deep is an error, not a stack overflow.
    depth: u32,
}

type R = Result<i64, ProgError>;

impl Parser<'_> {
    fn peek(&self) -> Option<&str> {
        self.t.get(self.i).map(|s| s.as_str())
    }
    fn or(&mut self) -> R {
        let mut v = self.xor()?;
        while self.peek() == Some(OR) {
            self.i += 1;
            v |= self.xor()?;
        }
        Ok(v)
    }
    fn xor(&mut self) -> R {
        let mut v = self.and()?;
        while self.peek() == Some(XOR) {
            self.i += 1;
            v ^= self.and()?;
        }
        Ok(v)
    }
    fn and(&mut self) -> R {
        let mut v = self.shift()?;
        while self.peek() == Some(AND) {
            self.i += 1;
            v &= self.shift()?;
        }
        Ok(v)
    }
    fn shift(&mut self) -> R {
        let mut v = self.additive()?;
        while matches!(self.peek(), Some(SHL) | Some(SHR)) {
            let op = self.peek().unwrap().to_string();
            self.i += 1;
            let n = self.additive()?;
            if !(0..=63).contains(&n) {
                return Err(ProgError::Shift);
            }
            v = if op == SHL { v.wrapping_shl(n as u32) } else { v >> n };
        }
        Ok(v)
    }
    fn additive(&mut self) -> R {
        let mut v = self.term()?;
        while matches!(self.peek(), Some(PLUS) | Some(MINUS)) {
            let op = self.peek().unwrap().to_string();
            self.i += 1;
            let r = self.term()?;
            v = if op == PLUS { v.wrapping_add(r) } else { v.wrapping_sub(r) };
        }
        Ok(v)
    }
    fn term(&mut self) -> R {
        let mut v = self.unary()?;
        while matches!(self.peek(), Some(TIMES) | Some(DIVIDE) | Some(MOD)) {
            let op = self.peek().unwrap().to_string();
            self.i += 1;
            let r = self.unary()?;
            v = if op == TIMES {
                v.wrapping_mul(r)
            } else {
                if r == 0 {
                    return Err(ProgError::DivZero);
                }
                if op == DIVIDE { v.wrapping_div(r) } else { v.wrapping_rem(r) }
            };
        }
        Ok(v)
    }
    fn unary(&mut self) -> R {
        self.depth += 1;
        let r = if self.depth > 200 { Err(ProgError::Syntax) } else { self.unary_at() };
        self.depth -= 1;
        r
    }
    fn unary_at(&mut self) -> R {
        match self.peek() {
            Some(MINUS) => {
                self.i += 1;
                Ok(self.unary()?.wrapping_neg())
            }
            Some(NOT) => {
                self.i += 1;
                Ok(!self.unary()?)
            }
            _ => self.primary(),
        }
    }
    fn primary(&mut self) -> R {
        let tok = self.peek().ok_or(ProgError::Syntax)?.to_string();
        if is_number(Some(&tok)) {
            self.i += 1;
            return value_of(&tok, self.radix).ok_or(ProgError::Syntax);
        }
        if tok == OPEN {
            self.i += 1;
            let v = self.or()?;
            match self.peek() {
                Some(CLOSE) => self.i += 1,
                None => {}
                _ => return Err(ProgError::Syntax),
            }
            return Ok(v);
        }
        Err(ProgError::Syntax)
    }
}

/// The programmer keypad's line: tokens in the current radix, whether it shows a finished result,
/// and the last error.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgState {
    pub tokens: Vec<String>,
    pub radix: Radix,
    pub evaluated: bool,
    pub result: Option<i64>,
    pub error: Option<ProgError>,
}

impl Default for ProgState {
    fn default() -> Self {
        ProgState { tokens: vec![], radix: Radix::Dec, evaluated: false, result: None, error: None }
    }
}

impl ProgState {
    fn last(&self) -> Option<&str> {
        self.tokens.last().map(|s| s.as_str())
    }
    fn open_brackets(&self) -> i64 {
        self.tokens.iter().filter(|t| *t == OPEN).count() as i64 - self.tokens.iter().filter(|t| *t == CLOSE).count() as i64
    }
    fn ends_operand(&self) -> bool {
        is_number(self.last()) || self.last() == Some(CLOSE)
    }
    fn fresh(&self) -> ProgState {
        ProgState { radix: self.radix, ..Default::default() }
    }
    fn cleared(&self) -> ProgState {
        ProgState { error: None, ..self.clone() }
    }
    fn with(&self, tokens: Vec<String>) -> ProgState {
        ProgState { tokens, ..self.clone() }
    }
    fn plus(&self, more: &[&str]) -> Vec<String> {
        let mut t = self.tokens.clone();
        t.extend(more.iter().map(|s| s.to_string()));
        t
    }

    /// Continues from a result: its value as a number token (a negative one as "−" and its size).
    fn continued(&self) -> ProgState {
        let Some(v) = self.result else { return ProgState { tokens: self.tokens.clone(), radix: self.radix, ..Default::default() } };
        let t = if v < 0 && self.radix == Radix::Dec { vec![MINUS.to_string(), token_of(v.wrapping_neg(), self.radix)] } else { vec![token_of(v, self.radix)] };
        ProgState { tokens: t, radix: self.radix, ..Default::default() }
    }

    /// A digit 0–9 or A–F; ignored when the base doesn't have it or the number would no longer fit.
    pub fn digit(&self, d: char) -> ProgState {
        if !digit_allowed(d, self.radix) {
            return self.clone();
        }
        let d = d.to_ascii_uppercase();
        let base = if self.evaluated { self.fresh() } else { self.cleared() };
        let l = base.last().map(|s| s.to_string());
        if is_number(l.as_deref()) {
            let digits = digits_of(l.as_deref().unwrap());
            let next = if digits == "0" { d.to_string() } else { format!("{digits}{d}") };
            if u64::from_str_radix(&next, self.radix.radix()).is_err() {
                return base;
            }
            let mut t = base.tokens.clone();
            t.pop();
            t.push(format!("#{next}"));
            return base.with(t);
        }
        let mut t = if l.as_deref() == Some(CLOSE) { base.plus(&[TIMES]) } else { base.tokens.clone() };
        t.push(format!("#{d}"));
        base.with(t)
    }

    /// A two-sided operator. After a result, the line continues from it.
    pub fn operator(&self, op: &str) -> ProgState {
        let base = if self.evaluated { self.continued() } else { self.cleared() };
        let l = base.last().map(|s| s.to_string());
        match l.as_deref() {
            None | Some(OPEN) => {
                if op == MINUS { base.with(base.plus(&[op])) } else { base }
            }
            Some(x) if is_binary(x) || x == NOT => {
                if op == MINUS && x != MINUS {
                    return base.with(base.plus(&[op]));
                }
                let mut t = base.tokens.clone();
                t.pop();
                if t.is_empty() || t.last().is_some_and(|y| y == OPEN || is_binary(y)) {
                    base
                } else {
                    t.push(op.to_string());
                    base.with(t)
                }
            }
            _ => base.with(base.plus(&[op])),
        }
    }

    /// NOT, which flips every bit of what follows. After a result, it applies to the result.
    pub fn not(&self) -> ProgState {
        if self.evaluated {
            let c = self.continued();
            let mut t = vec![NOT.to_string(), OPEN.to_string()];
            t.extend(c.tokens.iter().cloned());
            t.push(CLOSE.to_string());
            return c.with(t);
        }
        let base = self.cleared();
        let mut t = if base.ends_operand() { base.plus(&[TIMES]) } else { base.tokens.clone() };
        t.push(NOT.to_string());
        base.with(t)
    }

    /// The single bracket key.
    pub fn bracket(&self) -> ProgState {
        let base = if self.evaluated { self.continued() } else { self.cleared() };
        if base.open_brackets() > 0 && base.ends_operand() {
            return base.with(base.plus(&[CLOSE]));
        }
        let mut t = if base.ends_operand() { base.plus(&[TIMES]) } else { base.tokens.clone() };
        t.push(OPEN.to_string());
        base.with(t)
    }

    /// ±: puts a minus in front of the number being typed, or takes it away.
    pub fn negate(&self) -> ProgState {
        let base = if self.evaluated { self.continued() } else { self.cleared() };
        let t = &base.tokens;
        if !is_number(t.last().map(|s| s.as_str())) {
            return if t.last().map(|s| s.as_str()) != Some(MINUS) { base.operator(MINUS) } else { base };
        }
        let n = t.len();
        let before = if n >= 2 { Some(t[n - 2].as_str()) } else { None };
        let before_that = if n >= 3 { Some(t[n - 3].as_str()) } else { None };
        let unary = before == Some(MINUS) && before_that.is_none_or(|b| is_binary(b) || b == OPEN || b == NOT);
        if unary {
            let mut nt = t[..n - 2].to_vec();
            nt.push(t[n - 1].clone());
            base.with(nt)
        } else {
            let mut nt = t[..n - 1].to_vec();
            nt.push(MINUS.to_string());
            nt.push(t[n - 1].clone());
            base.with(nt)
        }
    }

    pub fn backspace(&self) -> ProgState {
        let base = if self.evaluated { self.continued() } else { self.cleared() };
        let Some(l) = base.last().map(|s| s.to_string()) else { return base };
        let mut t = base.tokens.clone();
        t.pop();
        if is_number(Some(&l)) && l.len() > 2 {
            t.push(l[..l.len() - 1].to_string());
        }
        base.with(t)
    }

    pub fn clear(&self) -> ProgState {
        self.fresh()
    }

    /// Switches the base: every number typed so far is rewritten in the new base, keeping its value.
    pub fn with_radix(&self, r: Radix) -> ProgState {
        if r == self.radix {
            return self.clone();
        }
        let t = self.tokens.iter().map(|x| if is_number(Some(x)) { value_of(x, self.radix).map(|v| token_of(v, r)).unwrap_or_else(|| x.clone()) } else { x.clone() }).collect();
        ProgState { tokens: t, radix: r, ..self.clone() }
    }

    /// The value of the line as typed so far, or None when it isn't complete.
    pub fn preview(&self) -> Option<i64> {
        if self.evaluated {
            return self.result;
        }
        let l = self.last()?;
        if is_binary(l) || l == NOT {
            return None;
        }
        evaluate(&self.tokens, self.radix).ok()
    }

    pub fn finish(&self) -> ProgState {
        if self.tokens.is_empty() || self.evaluated {
            return self.clone();
        }
        match evaluate(&self.tokens, self.radix) {
            Ok(v) => ProgState { tokens: self.tokens.clone(), radix: self.radix, evaluated: true, result: Some(v), error: None },
            Err(e) => ProgState { error: Some(e), ..self.clone() },
        }
    }
}

/// The line: numbers as typed, operators spaced.
pub fn render(tokens: &[String]) -> String {
    let mut out = String::new();
    for (i, t) in tokens.iter().enumerate() {
        let prev = if i > 0 { Some(tokens[i - 1].as_str()) } else { None };
        if is_number(Some(t)) {
            out.push_str(digits_of(t));
        } else if t == MINUS && prev.is_none_or(|p| is_binary(p) || p == OPEN || p == NOT) {
            out.push('−');
        } else if is_binary(t) {
            out.push_str(&format!(" {t} "));
        } else if t == NOT {
            out.push_str("NOT ");
        } else {
            out.push_str(t);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_nesting_is_an_error() {
        let mut t: Vec<String> = std::iter::repeat_n(OPEN.to_string(), 5000).collect();
        t.push("1".into());
        assert_eq!(evaluate(&t, Radix::Dec), Err(ProgError::Syntax));
        let t: Vec<String> = std::iter::repeat_n(MINUS.to_string(), 5000).chain(["1".to_string()]).collect();
        assert_eq!(evaluate(&t, Radix::Dec), Err(ProgError::Syntax));
    }

    fn typed(keys: &[&str], radix: Radix) -> ProgState {
        let mut s = ProgState { radix, ..Default::default() };
        for k in keys {
            s = match *k {
                "=" => s.finish(),
                "±" => s.negate(),
                "()" => s.bracket(),
                "NOT" => s.not(),
                x if x.len() == 1 && x.chars().next().unwrap().is_ascii_alphanumeric() => s.digit(x.chars().next().unwrap()),
                op => s.operator(op),
            };
        }
        s
    }

    #[test]
    fn programmer() {
        let s = typed(&["F", "F", AND, "0", "F", "="], Radix::Hex);
        assert_eq!(s.result, Some(15));
        let s = typed(&["1", SHL, "4", "="], Radix::Dec);
        assert_eq!(s.result, Some(16));
        let s = typed(&["0", "±", "1", "="], Radix::Dec);
        assert_eq!(s.result, Some(-1));
        assert_eq!(format(-1, Radix::Hex), "FFFF FFFF FFFF FFFF");
        assert_eq!(format(-1, Radix::Oct), "1 777 777 777 777 777 777 777");
        let s = typed(&["7", DIVIDE, "0", "="], Radix::Dec);
        assert_eq!(s.error, Some(ProgError::DivZero));
        let s = typed(&["1", SHL, "6", "4", "="], Radix::Dec);
        assert_eq!(s.error, Some(ProgError::Shift));
        let s = typed(&["NOT", "0", "="], Radix::Dec);
        assert_eq!(s.result, Some(-1));
        let s = typed(&["1", "0"], Radix::Dec).with_radix(Radix::Bin);
        assert_eq!(s.tokens, vec!["#1010"]);
        let s = typed(&["1", "8", "4", "4", "6", "7", "4", "4", "0", "7", "3", "7", "0", "9", "5", "5", "1", "6", "1", "5", "9"], Radix::Dec);
        assert_eq!(s.tokens, vec!["#18446744073709551615"]);
        assert_eq!(s.preview(), Some(-1));
        assert_eq!(render(&typed(&["5", TIMES, "±", "3"], Radix::Dec).tokens), "5 × −3");
    }
}
