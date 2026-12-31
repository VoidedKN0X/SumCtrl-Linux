// SPDX-License-Identifier: GPL-3.0-only
//! The calculator's expression engine (Engine.kt). An expression is a list of key tokens exactly
//! as typed on the keypad ("1", "2", ".", "+", "sin(", "π", ")", "%"...), so backspace removes a
//! whole key and the display never has to be parsed back.
//!
//! Arithmetic (+ − × ÷, whole powers, %, !) is exact decimal maths with 34 significant digits, so
//! 0.1 + 0.2 is 0.3. Functions (sin, ln, √ of fractional powers...) go through double precision and
//! are rounded for display.

use std::collections::HashMap;

use num_bigint::BigInt;
use num_traits::One;

use super::dec::{d, Dec, Round, P34};

pub const PLUS: &str = "+";
pub const MINUS: &str = "−";
pub const TIMES: &str = "×";
pub const DIVIDE: &str = "÷";
pub const POWER: &str = "^";
pub const OPEN: &str = "(";
pub const CLOSE: &str = ")";
pub const PERCENT: &str = "%";
pub const FACTORIAL: &str = "!";
pub const POINT: &str = ".";
pub const PI: &str = "π";
pub const E: &str = "e";
pub const ANS: &str = "Ans";
/// The memory (M+, M−, MR); its value comes from the values passed to [evaluate] under this key.
pub const MEMORY: &str = "M";
/// A named value is typed as one token: this prefix and its name ("$rate").
pub const VAR_PREFIX: &str = "$";

pub const FUNCTIONS: [&str; 9] = ["sin(", "cos(", "tan(", "asin(", "acos(", "atan(", "ln(", "log(", "√("];
pub const BINARY: [&str; 5] = [PLUS, MINUS, TIMES, DIVIDE, POWER];

/// Largest decimal exponent a result may have before it counts as too big.
const MAX_EXP: i64 = 9_999;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CalcError {
    Syntax,
    DivZero,
    Domain,
    TooBig,
    UnknownValue,
}

type R<T> = Result<T, CalcError>;

pub fn is_digit(t: &str) -> bool {
    t.len() == 1 && t.as_bytes()[0].is_ascii_digit()
}
pub fn is_number_part(t: &str) -> bool {
    is_digit(t) || t == POINT
}
pub fn is_function(t: &str) -> bool {
    FUNCTIONS.contains(&t)
}
pub fn is_binary(t: &str) -> bool {
    BINARY.contains(&t)
}
pub fn is_variable(t: &str) -> bool {
    t == MEMORY || (t.chars().count() > 1 && t.starts_with(VAR_PREFIX))
}
pub fn is_constant(t: &str) -> bool {
    t == PI || t == E || t == ANS || is_variable(t)
}
/// The key a variable token is looked up under in the values passed to [evaluate].
pub fn variable_key(t: &str) -> &str {
    if t == MEMORY { MEMORY } else { t.strip_prefix(VAR_PREFIX).unwrap_or(t) }
}
pub fn variable_token(name: &str) -> String {
    format!("{VAR_PREFIX}{name}")
}
pub fn is_postfix(t: &str) -> bool {
    t == PERCENT || t == FACTORIAL
}
/// Whether something can follow [t] as an operand end (a number, constant, ")" or postfix).
pub fn ends_operand(t: Option<&str>) -> bool {
    t.is_some_and(|t| is_number_part(t) || is_constant(t) || t == CLOSE || is_postfix(t))
}

fn pi() -> Dec {
    d("3.141592653589793238462643383279503")
}
fn e() -> Dec {
    d("2.718281828459045235360287471352662")
}

/// Evaluates [tokens]. Missing closing brackets at the end are added. [degrees] sets the angle unit
/// for trig functions, [ans] is the value of "Ans", [values] holds the memory (under [MEMORY]) and
/// the named values (under their name).
pub fn evaluate(tokens: &[String], degrees: bool, ans: &Dec, values: &HashMap<String, Dec>) -> R<Dec> {
    if tokens.is_empty() {
        return Err(CalcError::Syntax);
    }
    let lx = lex(tokens, values)?;
    let mut p = Parser { lx, p: 0, degrees, ans: ans.clone(), depth: 0 };
    let v = p.expression()?;
    if p.p < p.lx.len() {
        return Err(CalcError::Syntax);
    }
    check(v.v)
}

#[derive(Clone, Debug)]
enum Lex {
    Num(Dec),
    Ans,
    Op(&'static str),
    Fn(String),
    Open,
    Close,
    Post(&'static str),
}

fn lex(tokens: &[String], values: &HashMap<String, Dec>) -> R<Vec<Lex>> {
    let mut out = vec![];
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        if is_number_part(t) {
            let mut s = String::new();
            while i < tokens.len() && is_number_part(&tokens[i]) {
                s.push_str(&tokens[i]);
                i += 1;
            }
            if s.matches('.').count() > 1 || s == "." {
                return Err(CalcError::Syntax);
            }
            let s = if s.starts_with('.') { format!("0{s}") } else if s.ends_with('.') { format!("{s}0") } else { s };
            out.push(Lex::Num(Dec::parse(&s).ok_or(CalcError::Syntax)?));
            continue;
        }
        let l = match t {
            PI => Lex::Num(pi()),
            E => Lex::Num(e()),
            ANS => Lex::Ans,
            _ if is_variable(t) => Lex::Num(values.get(variable_key(t)).cloned().ok_or(CalcError::UnknownValue)?),
            PLUS => Lex::Op(PLUS),
            MINUS | "-" => Lex::Op(MINUS),
            TIMES => Lex::Op(TIMES),
            DIVIDE => Lex::Op(DIVIDE),
            POWER => Lex::Op(POWER),
            OPEN => Lex::Open,
            CLOSE => Lex::Close,
            PERCENT => Lex::Post(PERCENT),
            FACTORIAL => Lex::Post(FACTORIAL),
            _ if is_function(t) => Lex::Fn(t[..t.len() - 1].to_string()),
            _ => return Err(CalcError::Syntax),
        };
        out.push(l);
        i += 1;
    }
    Ok(out)
}

/// A value, and whether it came straight from a "%" (so "a + b%" means a plus b percent of a).
struct V {
    v: Dec,
    percent: bool,
}

fn v(x: Dec) -> V {
    V { v: x, percent: false }
}

struct Parser {
    lx: Vec<Lex>,
    p: usize,
    degrees: bool,
    ans: Dec,
    /// How deep the brackets, functions and signs nest: too deep is an error, not a stack overflow.
    depth: u32,
}

/// Deeper nesting than this ("((((…", "−−−−…") is a syntax error.
const MAX_DEPTH: u32 = 200;

impl Parser {
    fn nested(&mut self, f: impl FnOnce(&mut Self) -> R<V>) -> R<V> {
        self.depth += 1;
        let r = if self.depth > MAX_DEPTH { Err(CalcError::Syntax) } else { f(self) };
        self.depth -= 1;
        r
    }

    fn peek(&self) -> Option<&Lex> {
        self.lx.get(self.p)
    }

    // expression := term (('+' | '−') term)*
    fn expression(&mut self) -> R<V> {
        self.nested(Self::expression_at)
    }

    fn expression_at(&mut self) -> R<V> {
        let mut left = self.term()?;
        loop {
            let op = match self.peek() {
                Some(Lex::Op(o)) if *o == PLUS || *o == MINUS => *o,
                _ => return Ok(left),
            };
            self.p += 1;
            let right = self.term()?;
            // "200 + 21%": 21 percent of 200 on top, like a shop calculator.
            let r = if right.percent { left.v.mul_mc(&right.v) } else { right.v };
            left = v(check(if op == PLUS { left.v.add_mc(&r) } else { left.v.sub_mc(&r) })?);
        }
    }

    // term := unary (('×' | '÷' | implicit) unary)*
    fn term(&mut self) -> R<V> {
        let mut left = self.unary()?;
        loop {
            match self.peek() {
                Some(Lex::Op(o)) if *o == TIMES || *o == DIVIDE => {
                    let op = *o;
                    self.p += 1;
                    let right = self.unary()?.v;
                    left = if op == TIMES {
                        v(check(left.v.mul_mc(&right))?)
                    } else {
                        v(check(left.v.div34(&right).ok_or(CalcError::DivZero)?)?)
                    };
                }
                // "2π", "3(4+1)", "2sin(30)", "(1+2)(3+4)": multiplication without a sign.
                Some(Lex::Num(_)) | Some(Lex::Ans) | Some(Lex::Open) | Some(Lex::Fn(_)) => {
                    let right = self.unary()?.v;
                    left = v(check(left.v.mul_mc(&right))?);
                }
                _ => return Ok(left),
            }
        }
    }

    // unary := '−' unary | power. So −2^2 is −4, like on paper.
    fn unary(&mut self) -> R<V> {
        self.nested(Self::unary_at)
    }

    fn unary_at(&mut self) -> R<V> {
        match self.peek() {
            Some(Lex::Op(o)) if *o == MINUS => {
                self.p += 1;
                let x = self.unary()?;
                Ok(V { v: x.v.neg(), percent: x.percent })
            }
            Some(Lex::Op(o)) if *o == PLUS => {
                self.p += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    // power := postfix ('^' unary)?   right-associative: 2^3^2 = 2^9
    fn power(&mut self) -> R<V> {
        let base = self.postfix()?;
        if let Some(Lex::Op(o)) = self.peek()
            && *o == POWER {
                self.p += 1;
                let exp = self.unary()?.v;
                return Ok(v(power(&base.v, &exp)?));
            }
        Ok(base)
    }

    // postfix := primary ('!' | '%')*
    fn postfix(&mut self) -> R<V> {
        let mut x = self.primary()?;
        while let Some(Lex::Post(op)) = self.peek() {
            let op = *op;
            self.p += 1;
            x = if op == PERCENT { V { v: x.v.div34(&Dec::int(100)).unwrap_or_else(Dec::zero), percent: true } } else { v(factorial(&x.v)?) };
        }
        Ok(x)
    }

    fn primary(&mut self) -> R<V> {
        match self.peek().cloned() {
            Some(Lex::Num(n)) => {
                self.p += 1;
                Ok(v(n))
            }
            Some(Lex::Ans) => {
                self.p += 1;
                Ok(v(self.ans.clone()))
            }
            Some(Lex::Open) => {
                self.p += 1;
                let x = self.expression()?;
                self.close_bracket()?;
                Ok(v(x.v))
            }
            Some(Lex::Fn(name)) => {
                self.p += 1;
                let arg = self.expression()?;
                self.close_bracket()?;
                Ok(v(self.function(&name, &arg.v)?))
            }
            _ => Err(CalcError::Syntax),
        }
    }

    /// A ")" — or nothing at the very end, so "sin(30" and "(2+3" still work.
    fn close_bracket(&mut self) -> R<()> {
        match self.peek() {
            Some(Lex::Close) => {
                self.p += 1;
                Ok(())
            }
            None => Ok(()),
            _ => Err(CalcError::Syntax),
        }
    }

    fn function(&self, name: &str, x: &Dec) -> R<Dec> {
        let dd = x.to_f64();
        let rad = if self.degrees { dd.to_radians() } else { dd };
        let deg = self.degrees;
        let ninety = Dec::int(90);
        let r: f64 = match name {
            "sin" => {
                if deg && x.is_multiple_of(180) { 0.0 } else { rad.sin() }
            }
            "cos" => {
                if deg && x.sub(&ninety).is_multiple_of(180) { 0.0 } else { rad.cos() }
            }
            "tan" => {
                if deg && x.sub(&ninety).is_multiple_of(180) {
                    return Err(CalcError::Domain);
                }
                if deg && x.is_multiple_of(180) { 0.0 } else { rad.tan() }
            }
            "asin" | "acos" => {
                if !(-1.0..=1.0).contains(&dd) {
                    return Err(CalcError::Domain);
                }
                let a = if name == "asin" { dd.asin() } else { dd.acos() };
                if deg { a.to_degrees() } else { a }
            }
            "atan" => {
                let a = dd.atan();
                if deg { a.to_degrees() } else { a }
            }
            "ln" => {
                if x.signum() <= 0 {
                    return Err(CalcError::Domain);
                }
                ln(x)
            }
            "log" => {
                if x.signum() <= 0 {
                    return Err(CalcError::Domain);
                }
                // Exact for powers of ten: log(1000) is 3, not 2.9999999999999996.
                let s = x.strip_trailing_zeros();
                if s.unscaled().is_one() {
                    return Ok(Dec::int(-s.scale()));
                }
                ln(x) / 10f64.ln()
            }
            "√" => {
                return x.sqrt(P34).ok_or(CalcError::Domain);
            }
            _ => return Err(CalcError::Syntax),
        };
        from_double(r)
    }
}

/// Natural log that also works for numbers outside the double range.
fn ln(x: &Dec) -> f64 {
    let s = x.strip_trailing_zeros();
    let digits = s.precision() - s.scale() - 1;
    let mantissa = s.move_point_left(digits).to_f64();
    mantissa.ln() + digits as f64 * 10f64.ln()
}

fn from_double(x: f64) -> R<Dec> {
    if x.is_nan() {
        return Err(CalcError::Domain);
    }
    if x.is_infinite() {
        return Err(CalcError::TooBig);
    }
    Dec::from_f64(x).ok_or(CalcError::Domain)
}

fn digits_of(x: &Dec) -> f64 {
    let s = x.abs().strip_trailing_zeros();
    (s.precision() - s.scale()) as f64
}

fn power(base: &Dec, exp: &Dec) -> R<Dec> {
    if base.is_zero() {
        if exp.signum() < 0 {
            return Err(CalcError::DivZero);
        }
        return Ok(if exp.is_zero() { Dec::one() } else { Dec::zero() });
    }
    let whole = exp.strip_trailing_zeros().scale() <= 0;
    // Rough size of the result, to refuse anything absurd before computing it.
    let b = base.to_f64().abs();
    let lg = if b != 0.0 && b.is_finite() { b.log10() } else { digits_of(base) };
    let size = exp.to_f64() * lg;
    if size.is_nan() || size.abs() > MAX_EXP as f64 {
        return Err(CalcError::TooBig);
    }
    if whole && exp.abs().cmp(&Dec::int(999_999)) != std::cmp::Ordering::Greater {
        let n = exp.to_i64().ok_or(CalcError::TooBig)?;
        return check(base.pow(n, P34).ok_or(CalcError::DivZero)?);
    }
    if base.signum() < 0 {
        // Odd roots of negatives, like (−8)^(1/3), are real; anything else isn't.
        let inv = Dec::one().div34(exp).ok_or(CalcError::Domain)?;
        let inv_whole = inv.round(12, Round::HalfEven).strip_trailing_zeros();
        if inv_whole.scale() <= 0 && inv_whole.trunc_bigint().bit(0) {
            return from_double(-(-base.to_f64()).powf(exp.to_f64()));
        }
        return Err(CalcError::Domain);
    }
    from_double(base.to_f64().powf(exp.to_f64()))
}

fn factorial(x: &Dec) -> R<Dec> {
    let s = x.strip_trailing_zeros();
    if s.signum() < 0 || s.scale() > 0 {
        return Err(CalcError::Domain);
    }
    if s.cmp(&Dec::int(3000)) == std::cmp::Ordering::Greater {
        return Err(CalcError::TooBig);
    }
    let n = s.to_i64().unwrap_or(0);
    let mut r = BigInt::one();
    for i in 2..=n {
        r *= i;
    }
    Ok(Dec::from_big(r).round(P34, Round::HalfEven))
}

fn check(x: Dec) -> R<Dec> {
    if x.is_zero() {
        return Ok(Dec::zero());
    }
    let s = x.strip_trailing_zeros();
    let exp = s.precision() - s.scale() - 1;
    if exp > MAX_EXP {
        return Err(CalcError::TooBig);
    }
    // Far too small to show: it's zero.
    if exp < -MAX_EXP {
        return Ok(Dec::zero());
    }
    Ok(x)
}

/// Up to this many digits before the decimal point a number is written out; above that it's shown as 1.5E20.
const WRITTEN_OUT: i64 = 15;

/// Rounds a result the way it's shown and reused: see [rounded_to] with 12 digits.
pub fn rounded(x: &Dec) -> Dec {
    rounded_to(x, 12)
}

/// `digits` significant digits, no trailing zeros. But never a digit before the decimal point turned into a 0
/// as long as the number is written out (up to 15 digits): 121932591483006 isn't 121932591483000.
pub fn rounded_to(x: &Dec, digits: u32) -> Dec {
    if x.is_zero() {
        return Dec::zero();
    }
    let before = x.precision() - x.scale();
    let digits = if (i64::from(digits)..=WRITTEN_OUT).contains(&before) { before as u32 } else { digits };
    x.round(digits, Round::HalfEven).strip_trailing_zeros()
}

/// The keys that type [x] back in, for continuing from a result. Very long or tiny numbers use
/// "Ans" instead, so nothing is lost.
pub fn tokens_of(x: &Dec) -> Vec<String> {
    let r = rounded(x);
    let plain = r.abs().to_plain_string();
    if plain.chars().count() > 16 {
        return vec![ANS.into()];
    }
    let mut out: Vec<String> = vec![];
    if r.signum() < 0 {
        out.push(MINUS.into());
    }
    out.extend(plain.chars().map(|c| c.to_string()));
    out
}

#[cfg(test)]
pub fn toks(s: &str) -> Vec<String> {
    // "12+3" style test input: every character a key, except named tokens in {braces}.
    let mut out = vec![];
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' {
            let mut t = String::new();
            for c2 in chars.by_ref() {
                if c2 == '}' {
                    break;
                }
                t.push(c2);
            }
            out.push(t);
        } else if c != ' ' {
            out.push(match c {
                '*' => TIMES.into(),
                '/' => DIVIDE.into(),
                '-' => MINUS.into(),
                _ => c.to_string(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str) -> R<String> {
        evaluate(&toks(s), true, &Dec::zero(), &HashMap::new()).map(|v| rounded(&v).to_plain_string())
    }

    #[test]
    fn arithmetic() {
        assert_eq!(ev("0.1+0.2").unwrap(), "0.3");
        assert_eq!(ev("200+21%").unwrap(), "242");
        assert_eq!(ev("200-10%").unwrap(), "180");
        assert_eq!(ev("50%").unwrap(), "0.5");
        assert_eq!(ev("2{π}").unwrap(), "6.28318530718");
        assert_eq!(ev("3(4+1)").unwrap(), "15");
        assert_eq!(ev("-2^2").unwrap(), "-4");
        assert_eq!(ev("2^3^2").unwrap(), "512");
        assert_eq!(ev("(2+3").unwrap(), "5");
        assert_eq!(ev("{sin(}30").unwrap(), "0.5");
        assert_eq!(ev("{sin(}180").unwrap(), "0");
        assert_eq!(ev("{cos(}90").unwrap(), "0");
        assert_eq!(ev("{tan(}90"), Err(CalcError::Domain));
        assert_eq!(ev("{log(}1000").unwrap(), "3");
        assert_eq!(ev("{√(}2").unwrap(), "1.41421356237");
        assert_eq!(ev("5!").unwrap(), "120");
        assert_eq!(ev("1/0"), Err(CalcError::DivZero));
        assert_eq!(ev("10^10000"), Err(CalcError::TooBig));
        assert_eq!(ev("(-8)^(1/3)").unwrap(), "-2");
        assert_eq!(ev("(-8)^0.5"), Err(CalcError::Domain));
        assert_eq!(ev("1/3*3").unwrap(), "1");
        assert_eq!(ev("{$x}+1"), Err(CalcError::UnknownValue));
        assert_eq!(ev("1+"), Err(CalcError::Syntax));
        assert_eq!(ev("{ln(}{e}").unwrap(), "1");
    }

    #[test]
    fn tokens() {
        assert_eq!(tokens_of(&d("-12.5")), vec!["−", "1", "2", ".", "5"]);
        assert_eq!(tokens_of(&d("12345678901234567")), vec![ANS]);
        assert_eq!(tokens_of(&d("0.000000000000123456")), vec![ANS]);
        assert_eq!(tokens_of(&d("0.1234567890123456789")).len(), 14);
    }

    /// Hostile input never panics or hangs: errors instead.
    #[test]
    fn hostile_input() {
        for s in ["1/0", "0^-1", "3000!", "3001!", "-1!", "0.5!", "9^9^9", "10^999999", "10^-999999", "(-1)^0.5", "{ln(}0", "{√(}-1", "1e", "+", "×", ")", "((", "%", "!"] {
            let _ = ev(s);
        }
        let deep = format!("{}1{}", "(".repeat(5000), ")".repeat(5000));
        assert!(ev(&deep).is_err());
        assert!(ev(&format!("{}1", "−".repeat(5000))).is_err());
        assert_eq!(ev(&format!("{}1{}", "(".repeat(50), ")".repeat(50))).unwrap(), "1");
        let long = "9".repeat(5000);
        let _ = ev(&long);
        let _ = ev(&format!("{long}×{long}"));
    }
}
