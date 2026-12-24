//! Strict JSON recognition with the grammar of JavaScript's `JSON.parse`.

use crate::{bounds::push, text::hex_digit, CoreError};

/// Whether the whole input is one strict JSON text. Iterative at any depth.
pub(crate) fn is_strict_json(input: &[u16]) -> Result<bool, CoreError> {
    let mut cursor = Cursor { input, pos: 0 };
    // One entry per open container: true for an object.
    let mut open: Vec<bool> = Vec::new();
    'value: loop {
        cursor.whitespace();
        let scalar = match cursor.peek() {
            Some(123) => {
                cursor.pos += 1;
                cursor.whitespace();
                if !cursor.eat(125) {
                    push(&mut open, true)?;
                    if !cursor.key() {
                        return Ok(false);
                    }
                    continue;
                }
                true
            }
            Some(91) => {
                cursor.pos += 1;
                cursor.whitespace();
                if !cursor.eat(93) {
                    push(&mut open, false)?;
                    continue;
                }
                true
            }
            Some(34) => cursor.string(),
            Some(45 | 48..=57) => cursor.number(),
            Some(116) => cursor.word("true"),
            Some(102) => cursor.word("false"),
            Some(110) => cursor.word("null"),
            _ => false,
        };
        if !scalar {
            return Ok(false);
        }
        loop {
            cursor.whitespace();
            match (open.last(), cursor.peek()) {
                (None, end) => return Ok(end.is_none()),
                (Some(&object), Some(44)) => {
                    cursor.pos += 1;
                    if object && !cursor.key() {
                        return Ok(false);
                    }
                    continue 'value;
                }
                (Some(true), Some(125)) | (Some(false), Some(93)) => {
                    cursor.pos += 1;
                    open.pop();
                }
                _ => return Ok(false),
            }
        }
    }
}

struct Cursor<'a> {
    input: &'a [u16],
    pos: usize,
}
impl Cursor<'_> {
    fn peek(&self) -> Option<u16> {
        self.input.get(self.pos).copied()
    }
    fn eat(&mut self, unit: u16) -> bool {
        let found = self.peek() == Some(unit);
        self.pos += usize::from(found);
        found
    }
    fn whitespace(&mut self) {
        while matches!(self.peek(), Some(9 | 10 | 13 | 32)) {
            self.pos += 1;
        }
    }
    /// A property name and its colon.
    fn key(&mut self) -> bool {
        self.whitespace();
        if !self.string() {
            return false;
        }
        self.whitespace();
        self.eat(58)
    }
    fn string(&mut self) -> bool {
        if !self.eat(34) {
            return false;
        }
        while let Some(unit) = self.peek() {
            self.pos += 1;
            match unit {
                34 => return true,
                0..=31 => return false,
                92 => match self.peek() {
                    Some(34 | 47 | 92 | 98 | 102 | 110 | 114 | 116) => self.pos += 1,
                    Some(117) => {
                        self.pos += 1;
                        let digits = self.input.get(self.pos..).and_then(|rest| rest.get(..4));
                        if !digits.is_some_and(|d| d.iter().all(|&c| hex_digit(c).is_some())) {
                            return false;
                        }
                        self.pos += 4;
                    }
                    _ => return false,
                },
                _ => {}
            }
        }
        false
    }
    fn digits(&mut self) -> bool {
        let start = self.pos;
        while matches!(self.peek(), Some(48..=57)) {
            self.pos += 1;
        }
        self.pos > start
    }
    fn number(&mut self) -> bool {
        self.eat(45);
        if !self.eat(48) && !self.digits() {
            return false;
        }
        if self.eat(46) && !self.digits() {
            return false;
        }
        if self.eat(101) || self.eat(69) {
            if !self.eat(43) {
                self.eat(45);
            }
            return self.digits();
        }
        true
    }
    fn word(&mut self, word: &str) -> bool {
        word.encode_utf16().all(|unit| self.eat(unit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strict(text: &str) -> bool {
        is_strict_json(&text.encode_utf16().collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn accepts_exactly_the_json_grammar() {
        for text in [
            "0",
            "-0.5e+10",
            " [ ] ",
            "{ }",
            "[1,2]",
            r#"{"a":{"b":[null,true]}}"#,
            r#""\u00e9\n""#,
            "[[],{}]",
        ] {
            assert!(strict(text), "{text}");
        }
        for text in [
            "",
            " ",
            "01",
            "1.",
            ".5",
            "+1",
            "1e",
            "-",
            "[1,]",
            "{,}",
            r#"{"a"}"#,
            r#"{"a":1,}"#,
            "[1}",
            "[",
            "tru",
            "nullx",
            "1 2",
            "\"\n\"",
            r#""\x""#,
            r#""\u12g4""#,
            "'a'",
            "\u{feff}1",
        ] {
            assert!(!strict(text), "{text}");
        }
    }

    #[test]
    fn deep_nesting_does_not_recurse() {
        let deep = "[".repeat(200_000) + &"]".repeat(200_000);
        assert!(strict(&deep));
    }
}
