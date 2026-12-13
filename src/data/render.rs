// SPDX-License-Identifier: GPL-3.0-only
//! A line of keys as text, with where each key starts in it (Render.kt). [starts] has one entry
//! per key plus one for the end (character offsets): key i is drawn from starts[i] up to
//! starts[i + 1], so a tap at a character can be turned back into a cursor position.

use super::engine as en;
use super::numfmt::NumFmt;

pub struct RenderedLine {
    pub text: String,
    pub starts: Vec<usize>,
}

impl RenderedLine {
    /// The character offset where the cursor before key [position] is drawn.
    pub fn offset_of(&self, position: usize) -> usize {
        self.starts[position.min(self.starts.len() - 1)]
    }

    /// The cursor position (0..number of keys) closest to the character offset [offset].
    pub fn position_at(&self, offset: usize) -> usize {
        let mut best = 0;
        let mut best_d = usize::MAX;
        for (i, s) in self.starts.iter().enumerate() {
            let d = s.abs_diff(offset);
            // On a tie the later position wins, so a tap on the space after an operator lands after it.
            if d <= best_d {
                best = i;
                best_d = d;
            }
        }
        best
    }
}

/// The typed keys as text: numbers grouped, operators spaced, inverse functions with ⁻¹, values by name.
pub fn tokens(tokens: &[String], fmt: &NumFmt) -> String {
    line(tokens, fmt).text
}

pub fn line(tokens: &[String], fmt: &NumFmt) -> RenderedLine {
    let mut sb = String::new();
    let mut len = 0usize;
    let mut starts = vec![0usize; tokens.len() + 1];
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        if en::is_number_part(t) {
            let run_start = i;
            let mut run = String::new();
            while i < tokens.len() && en::is_number_part(&tokens[i]) {
                run.push_str(&tokens[i]);
                i += 1;
            }
            let grouped = fmt.grouped(&run);
            // Every character but a grouping space is one key of the run.
            let mut key = run_start;
            for ch in grouped.chars() {
                if fmt.group == Some(ch) {
                    sb.push(ch);
                    len += 1;
                    continue;
                }
                if key < i {
                    starts[key] = len;
                    key += 1;
                }
                sb.push(ch);
                len += 1;
            }
            continue;
        }
        starts[i] = len;
        let prev = if i > 0 { Some(tokens[i - 1].as_str()) } else { None };
        let unary = t == en::MINUS && prev.is_none_or(|p| en::is_binary(p) || p == en::OPEN || en::is_function(p));
        let shown: String = if t == en::POWER {
            "^".into()
        } else if en::is_binary(t) && !unary {
            format!(" {t} ")
        } else if t == "asin(" {
            "sin⁻¹(".into()
        } else if t == "acos(" {
            "cos⁻¹(".into()
        } else if t == "atan(" {
            "tan⁻¹(".into()
        } else if en::is_variable(t) && t != en::MEMORY {
            en::variable_key(t).into()
        } else {
            t.into()
        };
        len += shown.chars().count();
        sb.push_str(&shown);
        i += 1;
    }
    starts[tokens.len()] = len;
    RenderedLine { text: sb, starts }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::engine::toks;
    use crate::data::numfmt::GROUP;

    #[test]
    fn renders() {
        let f = NumFmt::new(',', Some(GROUP), "EUR");
        let l = line(&toks("1234.5+-2"), &f);
        assert_eq!(l.text, "1\u{202F}234,5 + −2");
        assert_eq!(l.starts, vec![0, 2, 3, 4, 5, 6, 7, 10, 11, 12]);
        assert_eq!(l.position_at(9), 7);
        assert_eq!(l.position_at(8), 6);
        assert_eq!(tokens(&toks("{asin(}1{$rate}"), &f), "sin⁻¹(1rate");
    }
}
