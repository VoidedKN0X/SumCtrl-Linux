// SPDX-License-Identifier: GPL-3.0-only
//! Exact decimal numbers, the way the Android app uses Java's `BigDecimal`: an integer and a
//! decimal scale (value = unscaled × 10^−scale). Adding, subtracting and multiplying are exact;
//! dividing, powers and square roots are rounded to a number of significant digits (34, like
//! `MathContext.DECIMAL128`, unless said otherwise). So 0.1 + 0.2 is 0.3, and money sums never pick
//! up binary noise.

use std::cmp::Ordering;

use num_bigint::{BigInt, Sign};
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

/// Significant digits of `MathContext.DECIMAL128`.
pub const P34: u32 = 34;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Round {
    HalfEven,
    HalfUp,
    /// Towards positive infinity.
    Ceiling,
}

#[derive(Clone, Debug)]
pub struct Dec {
    u: BigInt,
    s: i64,
}

fn pow10(n: u64) -> BigInt {
    num_traits::pow(BigInt::from(10u32), n as usize)
}

/// Number of decimal digits of |u| (1 for 0).
fn digits(u: &BigInt) -> i64 {
    if u.is_zero() {
        return 1;
    }
    // A quick estimate from the bit length, corrected by comparing with a power of ten.
    let bits = u.bits() as f64;
    let mut d = ((bits - 1.0) * std::f64::consts::LOG10_2).floor() as i64 + 1;
    let a = u.abs();
    if a >= pow10(d as u64) {
        d += 1;
    } else if d > 1 && a < pow10((d - 1) as u64) {
        d -= 1;
    }
    d
}

/// Divides [u] by 10^[n] (n > 0) with rounding; [sticky] means something non-zero was already dropped below.
fn round_div(u: &BigInt, n: u64, mode: Round, sticky: bool) -> BigInt {
    if n == 0 {
        return u.clone();
    }
    let p = pow10(n);
    let (q, r) = u.div_rem(&p);
    if r.is_zero() && !sticky {
        return q;
    }
    let neg = u.is_negative();
    let r2 = r.abs() * 2u32;
    let half = r2.cmp(&p);
    let up = match mode {
        Round::Ceiling => !neg,
        Round::HalfUp => half != Ordering::Less,
        Round::HalfEven => match half {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => sticky || q.is_odd(),
        },
    };
    // `up` means away from zero, except Ceiling, which only goes up for positives.
    if up {
        if neg { q - 1 } else { q + 1 }
    } else {
        q
    }
}

impl Dec {
    pub fn zero() -> Dec {
        Dec { u: BigInt::zero(), s: 0 }
    }
    pub fn one() -> Dec {
        Dec { u: BigInt::one(), s: 0 }
    }
    pub fn int(i: i64) -> Dec {
        Dec { u: BigInt::from(i), s: 0 }
    }
    pub fn from_big(u: BigInt) -> Dec {
        Dec { u, s: 0 }
    }

    /// Like `BigDecimal(String)`: "12", "-1.5", ".5", "5.", "1E+3". None for anything else.
    pub fn parse(text: &str) -> Option<Dec> {
        let t = text.trim();
        if t.is_empty() {
            return None;
        }
        let (mant, exp) = match t.find(['e', 'E']) {
            Some(i) => (&t[..i], t[i + 1..].parse::<i64>().ok()?),
            None => (t, 0),
        };
        let (neg, body) = match mant.as_bytes().first()? {
            b'-' => (true, &mant[1..]),
            b'+' => (false, &mant[1..]),
            _ => (false, mant),
        };
        let (ip, fp) = match body.find('.') {
            Some(i) => (&body[..i], &body[i + 1..]),
            None => (body, ""),
        };
        if ip.is_empty() && fp.is_empty() {
            return None;
        }
        if !ip.bytes().all(|b| b.is_ascii_digit()) || !fp.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if exp.abs() > 100_000_000 {
            return None;
        }
        let mut u: BigInt = format!("{ip}{fp}").parse().ok()?;
        if neg {
            u = -u;
        }
        Some(Dec { u, s: fp.len() as i64 - exp })
    }

    pub fn signum(&self) -> i32 {
        match self.u.sign() {
            Sign::Minus => -1,
            Sign::NoSign => 0,
            Sign::Plus => 1,
        }
    }
    pub fn is_zero(&self) -> bool {
        self.u.is_zero()
    }
    pub fn scale(&self) -> i64 {
        self.s
    }
    pub fn unscaled(&self) -> &BigInt {
        &self.u
    }
    /// Significant digits in the unscaled value.
    pub fn precision(&self) -> i64 {
        digits(&self.u)
    }
    pub fn neg(&self) -> Dec {
        Dec { u: -self.u.clone(), s: self.s }
    }
    pub fn abs(&self) -> Dec {
        Dec { u: self.u.abs(), s: self.s }
    }

    fn aligned(&self, o: &Dec) -> (BigInt, BigInt, i64) {
        match self.s.cmp(&o.s) {
            Ordering::Equal => (self.u.clone(), o.u.clone(), self.s),
            Ordering::Less => (&self.u * pow10((o.s - self.s) as u64), o.u.clone(), o.s),
            Ordering::Greater => (self.u.clone(), &o.u * pow10((self.s - o.s) as u64), self.s),
        }
    }

    pub fn add(&self, o: &Dec) -> Dec {
        let (a, b, s) = self.aligned(o);
        Dec { u: a + b, s }
    }
    pub fn sub(&self, o: &Dec) -> Dec {
        let (a, b, s) = self.aligned(o);
        Dec { u: a - b, s }
    }
    pub fn mul(&self, o: &Dec) -> Dec {
        Dec { u: &self.u * &o.u, s: self.s + o.s }
    }
    pub fn add_mc(&self, o: &Dec) -> Dec {
        self.add(o).round(P34, Round::HalfEven)
    }
    pub fn sub_mc(&self, o: &Dec) -> Dec {
        self.sub(o).round(P34, Round::HalfEven)
    }
    pub fn mul_mc(&self, o: &Dec) -> Dec {
        self.mul(o).round(P34, Round::HalfEven)
    }

    /// Rounded to [prec] significant digits (like `round(MathContext(prec, mode))`).
    pub fn round(&self, prec: u32, mode: Round) -> Dec {
        let d = self.precision();
        let drop = d - prec as i64;
        if drop <= 0 {
            return self.clone();
        }
        let u = round_div(&self.u, drop as u64, mode, false);
        let r = Dec { u, s: self.s - drop };
        // Rounding up can add a digit (999 → 1000).
        if r.precision() > prec as i64 { r.round(prec, mode) } else { r }
    }

    /// With exactly [scale] decimals (like `setScale(scale, mode)`).
    pub fn set_scale(&self, scale: i64, mode: Round) -> Dec {
        match scale.cmp(&self.s) {
            Ordering::Equal => self.clone(),
            Ordering::Greater => Dec { u: &self.u * pow10((scale - self.s) as u64), s: scale },
            Ordering::Less => Dec { u: round_div(&self.u, (self.s - scale) as u64, mode, false), s: scale },
        }
    }

    pub fn strip_trailing_zeros(&self) -> Dec {
        if self.u.is_zero() {
            return Dec::zero();
        }
        let mut u = self.u.clone();
        let mut s = self.s;
        let ten = BigInt::from(10u32);
        loop {
            let (q, r) = u.div_rem(&ten);
            if !r.is_zero() {
                break;
            }
            u = q;
            s -= 1;
        }
        Dec { u, s }
    }

    /// Trailing zeros removed, but never below [scale] decimals (Java's preferred scale).
    fn strip_to(&self, scale: i64) -> Dec {
        let mut r = self.clone();
        let ten = BigInt::from(10u32);
        while r.s > scale {
            let (q, rem) = r.u.div_rem(&ten);
            if !rem.is_zero() {
                break;
            }
            r = Dec { u: q, s: r.s - 1 };
        }
        r
    }

    /// [self] ÷ [o] to [prec] significant digits (like `divide(o, MathContext(prec))`). None for ÷ 0.
    pub fn div(&self, o: &Dec, prec: u32) -> Option<Dec> {
        if o.is_zero() {
            return None;
        }
        let preferred = self.s - o.s;
        if self.is_zero() {
            return Some(Dec { u: BigInt::zero(), s: preferred.clamp(-1_000_000, 1_000_000) });
        }
        // Scale the dividend so that the integer quotient has at least prec + 2 digits.
        let k = (prec as i64 + 2 + digits(&o.u) - digits(&self.u)).max(0);
        let num = &self.u * pow10(k as u64);
        let (q, r) = num.div_rem(&o.u);
        let mut res = Dec { u: q, s: self.s - o.s + k };
        let sticky = !r.is_zero();
        let d = res.precision();
        let drop = d - prec as i64;
        if drop > 0 {
            let u = round_div(&res.u, drop as u64, Round::HalfEven, sticky);
            res = Dec { u, s: res.s - drop };
            if res.precision() > prec as i64 {
                res = res.round(prec, Round::HalfEven);
            }
        }
        Some(if sticky { res } else { res.strip_to(preferred) })
    }

    pub fn div34(&self, o: &Dec) -> Option<Dec> {
        self.div(o, P34)
    }

    /// [self]^[n] to [prec] significant digits (like `pow(n, MathContext(prec))`; negative [n] is 1 ÷ x^|n|).
    pub fn pow(&self, n: i64, prec: u32) -> Option<Dec> {
        if n == 0 {
            return Some(Dec::one());
        }
        let work = prec + 12;
        let mut result = Dec::one();
        let mut base = self.clone();
        let mut e = n.unsigned_abs();
        while e > 0 {
            if e & 1 == 1 {
                result = result.mul(&base).round(work, Round::HalfEven);
            }
            e >>= 1;
            if e > 0 {
                base = base.mul(&base).round(work, Round::HalfEven);
            }
        }
        if n < 0 {
            Dec::one().div(&result, prec)
        } else {
            Some(result.round(prec, Round::HalfEven))
        }
    }

    /// The square root to [prec] significant digits (None for negatives).
    pub fn sqrt(&self, prec: u32) -> Option<Dec> {
        if self.signum() < 0 {
            return None;
        }
        if self.is_zero() {
            return Some(Dec { u: BigInt::zero(), s: self.s / 2 });
        }
        // value = u × 10^−s. Make the scale even and the integer long enough for prec + 2 root digits.
        let mut u = self.u.clone();
        let mut s = self.s;
        let want = 2 * (prec as i64 + 2);
        let mut extra = (want - digits(&u)).max(0);
        if (s + extra) % 2 != 0 {
            extra += 1;
        }
        u *= pow10(extra as u64);
        s += extra;
        let r = u.sqrt();
        let sticky = &r * &r != u;
        let mut res = Dec { u: r, s: s / 2 };
        let drop = res.precision() - prec as i64;
        if drop > 0 {
            res = Dec { u: round_div(&res.u, drop as u64, Round::HalfEven, sticky), s: res.s - drop };
            if res.precision() > prec as i64 {
                res = res.round(prec, Round::HalfEven);
            }
        }
        Some(if sticky { res } else { res.strip_to(self.s / 2) })
    }

    /// Whether [self] is a whole multiple of [of].
    pub fn is_multiple_of(&self, of: i64) -> bool {
        let m = BigInt::from(of);
        if self.s <= 0 {
            return (&self.u * pow10((-self.s) as u64)).mod_floor(&m).is_zero();
        }
        self.u.mod_floor(&(m * pow10(self.s as u64))).is_zero()
    }

    /// The whole number, when [self] is one (after removing trailing zeros).
    pub fn to_bigint(&self) -> Option<BigInt> {
        let st = self.strip_trailing_zeros();
        if st.s > 0 {
            return None;
        }
        Some(st.u * pow10((-st.s) as u64))
    }

    /// Truncated towards zero (like `toBigInteger()`).
    pub fn trunc_bigint(&self) -> BigInt {
        if self.s <= 0 {
            &self.u * pow10((-self.s) as u64)
        } else {
            &self.u / pow10(self.s as u64)
        }
    }

    pub fn to_i64(&self) -> Option<i64> {
        self.to_bigint()?.to_i64()
    }

    pub fn to_f64(&self) -> f64 {
        format!("{}e{}", self.u, -self.s).parse().unwrap_or(f64::NAN)
    }

    /// Like `BigDecimal(d.toString())`; None for NaN and infinities.
    pub fn from_f64(d: f64) -> Option<Dec> {
        if !d.is_finite() {
            return None;
        }
        Dec::parse(&format!("{d:e}"))
    }

    /// Moves the decimal point [n] places to the left (×10^−n).
    pub fn move_point_left(&self, n: i64) -> Dec {
        let r = Dec { u: self.u.clone(), s: self.s + n };
        if r.s < 0 { r.set_scale(0, Round::HalfEven) } else { r }
    }

    /// Like `toPlainString()`: no exponent.
    pub fn to_plain_string(&self) -> String {
        if self.s <= 0 {
            if self.u.is_zero() {
                return "0".into();
            }
            return format!("{}{}", self.u, "0".repeat((-self.s) as usize));
        }
        let neg = self.u.is_negative();
        let digits = self.u.abs().to_string();
        let s = self.s as usize;
        let body = if digits.len() > s {
            format!("{}.{}", &digits[..digits.len() - s], &digits[digits.len() - s..])
        } else {
            format!("0.{}{}", "0".repeat(s - digits.len()), digits)
        };
        if neg { format!("-{body}") } else { body }
    }

    pub fn cmp(&self, o: &Dec) -> Ordering {
        let (a, b, _) = self.aligned(o);
        a.cmp(&b)
    }
    pub fn eq_num(&self, o: &Dec) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}

impl std::fmt::Display for Dec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_plain_string())
    }
}

pub fn d(s: &str) -> Dec {
    Dec::parse(s).expect("a valid decimal")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        assert_eq!(d("0.1").add(&d("0.2")).to_plain_string(), "0.3");
        assert_eq!(d("1").div34(&d("3")).unwrap().to_plain_string(), "0.3333333333333333333333333333333333");
        assert_eq!(d("2").div34(&d("3")).unwrap().to_plain_string(), "0.6666666666666666666666666666666667");
        assert_eq!(d("10").div34(&d("4")).unwrap().to_plain_string(), "2.5");
        assert_eq!(d("100").div34(&d("4")).unwrap().to_plain_string(), "25");
        assert_eq!(d("2").sqrt(34).unwrap().to_plain_string(), "1.414213562373095048801688724209698");
        assert_eq!(d("9").sqrt(34).unwrap().to_plain_string(), "3");
        assert_eq!(d("0.25").sqrt(34).unwrap().to_plain_string(), "0.5");
        assert_eq!(d("2").pow(10, 34).unwrap().to_plain_string(), "1024");
        assert_eq!(d("2").pow(-2, 34).unwrap().to_plain_string(), "0.25");
        assert_eq!(d("1.005").set_scale(2, Round::HalfUp).to_plain_string(), "1.01");
        assert_eq!(d("-1.005").set_scale(2, Round::HalfUp).to_plain_string(), "-1.01");
        assert_eq!(d("1.001").set_scale(2, Round::Ceiling).to_plain_string(), "1.01");
        assert_eq!(d("-1.009").set_scale(2, Round::Ceiling).to_plain_string(), "-1.00");
        assert_eq!(d("2.5").round(1, Round::HalfEven).to_plain_string(), "2");
        assert_eq!(d("3.5").round(1, Round::HalfEven).to_plain_string(), "4");
        assert_eq!(d("999.96").round(4, Round::HalfEven).to_plain_string(), "1000");
        assert_eq!(d("1E+3").to_plain_string(), "1000");
        assert_eq!(d(".5").to_plain_string(), "0.5");
        assert_eq!(d("5.").to_plain_string(), "5");
        assert!(Dec::parse("1.2.3").is_none());
        assert!(Dec::parse("-").is_none());
        assert!(d("360").is_multiple_of(180));
        assert!(!d("90").is_multiple_of(180));
        assert!(d("-180.0").is_multiple_of(180));
        assert_eq!(d("1200").strip_trailing_zeros().scale(), -2);
        assert_eq!(Dec::from_f64(0.1).unwrap().to_plain_string(), "0.1");
        assert_eq!(d("123.456").precision(), 6);
        assert_eq!(d("-0.001").to_plain_string(), "-0.001");
    }
}
