// SPDX-License-Identifier: GPL-3.0-only
//! How numbers look everywhere in SumCtrl (NumFmt.kt): the decimal separator (the phone's, or a
//! fixed comma or point) and optional thousands grouping. Input fields accept both "," and "."
//! whatever is chosen here.

use super::dec::{Dec, Round};
use super::engine;
use super::settings::{DecimalSeparator, Settings};

/// A thin no-break space never clashes with either separator.
pub const GROUP: char = '\u{202F}';

#[derive(Clone, Debug, PartialEq)]
pub struct NumFmt {
    pub decimal: char,
    pub group: Option<char>,
    /// The currency symbol for money amounts in the work tools, e.g. "€".
    pub currency: String,
}

/// The phone's decimal separator: the locale's (LC_NUMERIC), else the UI language's.
pub fn phone_decimal() -> char {
    static D: std::sync::OnceLock<char> = std::sync::OnceLock::new();
    *D.get_or_init(|| {
        // GTK has called setlocale(LC_ALL, "") by now; localeconv tells the separator.
        let from_locale = unsafe {
            let lc = libc::localeconv();
            if lc.is_null() || (*lc).decimal_point.is_null() { None } else { std::ffi::CStr::from_ptr((*lc).decimal_point).to_str().ok().and_then(|s| s.chars().next()) }
        };
        let lang_name = std::env::var("LC_ALL").ok().filter(|s| !s.is_empty()).or_else(|| std::env::var("LC_NUMERIC").ok().filter(|s| !s.is_empty())).or_else(|| std::env::var("LANG").ok()).unwrap_or_default();
        // musl's C.UTF-8 always says ".": then the language decides, as Android does.
        let by_lang = if ["nl", "fr", "de"].iter().any(|l| lang_name.starts_with(l)) {
            ','
        } else if lang_name.starts_with("en") {
            '.'
        } else if ["nl", "fr", "de"].contains(&crate::i18n::lang()) {
            ','
        } else {
            '.'
        };
        match from_locale {
            Some(',') => ',',
            _ => by_lang,
        }
    })
}

impl NumFmt {
    pub fn new(decimal: char, group: Option<char>, currency_code: &str) -> NumFmt {
        NumFmt { decimal, group, currency: currency_symbol(currency_code).to_string() }
    }

    pub fn from(s: &Settings) -> NumFmt {
        let decimal = match s.decimal_separator {
            DecimalSeparator::Comma => ',',
            DecimalSeparator::Point => '.',
            DecimalSeparator::Phone => phone_decimal(),
        };
        NumFmt::new(decimal, if s.group_thousands { Some(GROUP) } else { None }, &s.currency)
    }

    pub fn current() -> NumFmt {
        NumFmt::from(&super::settings::load())
    }

    /// A calculator result: 12 significant digits (whole numbers up to 15 in full), scientific notation when very big or very small.
    pub fn result(&self, v: &Dec) -> String {
        let r = engine::rounded(v);
        if r.is_zero() {
            return "0".into();
        }
        let exp = r.precision() - r.scale() - 1;
        if !(-9..15).contains(&exp) {
            return self.scientific(&r, exp);
        }
        self.grouped(&r.to_plain_string())
    }

    /// A converted value: up to [significant] significant digits (whole numbers up to 15 in full), no trailing zeros.
    pub fn number_sig(&self, v: &Dec, significant: u32) -> String {
        if v.is_zero() {
            return "0".into();
        }
        let r = engine::rounded_to(v, significant);
        let exp = r.precision() - r.scale() - 1;
        if !(-9..15).contains(&exp) {
            return self.scientific(&r, exp);
        }
        self.grouped(&r.to_plain_string())
    }

    pub fn number(&self, v: &Dec) -> String {
        self.number_sig(v, 10)
    }

    /// Money: always two decimals, with the currency symbol.
    pub fn money(&self, v: &Dec) -> String {
        format!("{} {}", self.currency, self.grouped(&v.set_scale(2, Round::HalfUp).to_plain_string()))
    }

    /// A percentage with up to two decimals: "21 %", "12,5 %".
    pub fn percent(&self, v: &Dec) -> String {
        let mut r = v.set_scale(2, Round::HalfUp).strip_trailing_zeros();
        if r.scale() < 0 {
            r = r.set_scale(0, Round::HalfUp);
        }
        format!("{}\u{a0}%", self.grouped(&r.to_plain_string()))
    }

    fn scientific(&self, r: &Dec, exp: i64) -> String {
        let mut m = r.move_point_left(exp).round(10, Round::HalfEven).strip_trailing_zeros();
        if m.scale() < 0 {
            m = m.set_scale(0, Round::HalfEven);
        }
        let m = m.to_plain_string().replace('-', "−").replace('.', &self.decimal.to_string());
        format!("{m}E{exp}")
    }

    /// "-1234567.5" → "−1 234 567,5" (with the chosen separators).
    pub fn grouped(&self, plain: &str) -> String {
        let neg = plain.starts_with('-');
        let body = plain.strip_prefix('-').unwrap_or(plain);
        let (int_part, frac) = match body.find('.') {
            Some(i) => (&body[..i], Some(&body[i + 1..])),
            None => (body, None),
        };
        let mut sb = String::new();
        let n = int_part.chars().count();
        match self.group {
            Some(g) if n > 3 => {
                for (i, c) in int_part.chars().enumerate() {
                    if i > 0 && (n - i) % 3 == 0 {
                        sb.push(g);
                    }
                    sb.push(c);
                }
            }
            _ => sb.push_str(int_part),
        }
        if let Some(f) = frac {
            sb.push(self.decimal);
            sb.push_str(f);
        }
        if neg { format!("−{sb}") } else { sb }
    }

    /// A number for the clipboard: the rounded result with the chosen decimal separator, no grouping.
    pub fn plain(&self, v: &Dec) -> String {
        engine::rounded(v).to_plain_string().replace('.', &self.decimal.to_string())
    }
}

/// Reads a typed number. "," and "." both work as the decimal separator; when both appear, the
/// last one is the decimal separator and the others are thousands groups.
pub fn parse(text: &str) -> Option<Dec> {
    let mut t: String = text.trim().chars().filter(|c| *c != '\u{202F}' && *c != '\u{00A0}' && *c != ' ').map(|c| if c == '−' { '-' } else { c }).collect();
    if t.is_empty() || t == "-" {
        return None;
    }
    let last = t.rfind([',', '.']);
    if let Some(i) = last {
        let head: String = t[..i].chars().filter(|c| *c != ',' && *c != '.').collect();
        t = format!("{head}.{}", &t[i + 1..]);
    }
    // No exponents typed by hand (Kotlin's toBigDecimalOrNull would take them; keep it simple and strict).
    if t.contains(['e', 'E']) {
        return None;
    }
    Dec::parse(&t)
}

/// Common currencies; amounts are only labelled with them, never converted.
pub const CURRENCIES: [&str; 13] = ["EUR", "USD", "GBP", "CHF", "SEK", "NOK", "DKK", "PLN", "CZK", "HUF", "CAD", "AUD", "JPY"];

pub fn currency_symbol(code: &str) -> &str {
    match code {
        "EUR" => "€",
        "USD" => "$",
        "GBP" => "£",
        "CHF" => "CHF",
        "SEK" | "NOK" => "kr",
        "DKK" => "kr.",
        "PLN" => "zł",
        "CZK" => "Kč",
        "HUF" => "Ft",
        "CAD" => "CA$",
        "AUD" => "A$",
        "JPY" => "¥",
        _ => code,
    }
}

/// "Euro (€)", in the phone's language.
pub fn currency_label(code: &str) -> String {
    use crate::i18n::t;
    let name = match code {
        "EUR" => t("Euro"),
        "USD" => t("US Dollar"),
        "GBP" => t("British Pound"),
        "CHF" => t("Swiss Franc"),
        "SEK" => t("Swedish Krona"),
        "NOK" => t("Norwegian Krone"),
        "DKK" => t("Danish Krone"),
        "PLN" => t("Polish Zloty"),
        "CZK" => t("Czech Koruna"),
        "HUF" => t("Hungarian Forint"),
        "CAD" => t("Canadian Dollar"),
        "AUD" => t("Australian Dollar"),
        "JPY" => t("Japanese Yen"),
        _ => return code.to_string(),
    };
    format!("{name} ({})", currency_symbol(code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::dec::d;

    #[test]
    fn formats() {
        let f = NumFmt::new(',', Some(GROUP), "EUR");
        assert_eq!(f.result(&d("-1234567.5")), "−1\u{202F}234\u{202F}567,5");
        assert_eq!(f.result(&d("1E20")), "1E20");
        assert_eq!(f.result(&d("0.0000000001234")), "1,234E-10");
        assert_eq!(f.money(&d("1234.005")), "€ 1\u{202F}234,01");
        assert_eq!(f.percent(&d("12.5")), "12,5\u{a0}%");
        assert_eq!(f.percent(&d("20.00")), "20\u{a0}%");
        let p = NumFmt::new('.', None, "USD");
        assert_eq!(p.result(&d("1234.5")), "1234.5");
        assert_eq!(p.number(&d("2.54000000000001")), "2.54");
    }

    // LongNumbersTest.kt
    #[test]
    fn a_long_whole_number_keeps_all_its_digits() {
        let f = NumFmt::new('.', Some(' '), "EUR");
        for (v, shown) in [
            ("121932591483006", "121 932 591 483 006"),
            ("-121932591483006", "−121 932 591 483 006"),
            ("1000000000001", "1 000 000 000 001"),
            ("999999999999999", "999 999 999 999 999"),
            ("1234567890123.45", "1 234 567 890 123"),
            // As it was.
            ("123456789012", "123 456 789 012"),
            ("123456.7890123", "123 456.789012"),
            ("0.3333333333333333333", "0.333333333333"),
            ("99999999999999.98", "100 000 000 000 000"),
            ("999999999999999.7", "1E15"),
            ("1234567890987654", "1.234567891E15"),
            ("-1000000000000001", "−1E15"),
            ("150000000000000000000", "1.5E20"),
            ("0", "0"),
        ] {
            assert_eq!(f.result(&d(v)), shown, "{v}");
        }
        for (v, shown) in [("123456789012", "123 456 789 012"), ("12345678901.23", "12 345 678 901"), ("1234567890.12", "1 234 567 890"), ("0.3333333333333333333", "0.3333333333")] {
            assert_eq!(f.number(&d(v)), shown, "{v}");
        }
        assert_eq!(f.plain(&d("121932591483006")), "121932591483006");
        // Going on from a long result starts from the same number.
        assert_eq!(engine::tokens_of(&d("121932591483006")).concat(), "121932591483006");
    }

    #[test]
    fn parses() {
        assert_eq!(parse("1.234,5").unwrap().to_plain_string(), "1234.5");
        assert_eq!(parse("1,234.5").unwrap().to_plain_string(), "1234.5");
        assert_eq!(parse("12,5").unwrap().to_plain_string(), "12.5");
        assert_eq!(parse("−3").unwrap().to_plain_string(), "-3");
        assert!(parse("-").is_none());
        assert!(parse("").is_none());
        assert!(parse("1-2").is_none());
    }
}
