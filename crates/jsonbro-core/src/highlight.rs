//! The parts of a formatted line, for coloring it.

use crate::{CoreError, FormattedDocument};
use std::ops::Range;

/// What a part of a formatted line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineTokenKind {
    /// A property name, with its quotes.
    Key,
    /// A string value, with its quotes.
    String,
    /// A number.
    Number,
    /// `true` or `false`.
    Boolean,
    /// `null`.
    Null,
    /// `{` or `}`.
    Brace,
    /// `[` or `]`.
    Bracket,
    /// `:` after a property name.
    Colon,
    /// `,` between items.
    Comma,
}
/// One part of a formatted line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineToken {
    /// What it is.
    pub kind: LineTokenKind,
    /// UTF-16 units of the line's text.
    pub range: Range<usize>,
}

impl FormattedDocument {
    /// The parts of a line, in order. Spaces are left out.
    ///
    /// They are found while iterating, so a view can stop where a long line leaves it.
    ///
    /// ```
    /// use jsonbro_core::{format, parse, FormatOptions, LineTokenKind, ParseOptions};
    ///
    /// let document = parse(r#"{"n": 1}"#, &ParseOptions::default())?;
    /// let formatted = format(&document, &FormatOptions::default())?;
    /// let tokens: Vec<_> = formatted
    ///     .line_tokens(1)?
    ///     .map(|token| (token.kind, token.range))
    ///     .collect();
    /// assert_eq!(
    ///     tokens,
    ///     [
    ///         (LineTokenKind::Key, 2..5),
    ///         (LineTokenKind::Colon, 5..6),
    ///         (LineTokenKind::Number, 7..8),
    ///     ]
    /// );
    /// # Ok::<(), jsonbro_core::CoreError>(())
    /// ```
    pub fn line_tokens(
        &self,
        line: usize,
    ) -> Result<impl Iterator<Item = LineToken> + '_, CoreError> {
        self.line_text(line).map(tokens)
    }
}

pub(crate) fn tokens(text: &[u16]) -> impl Iterator<Item = LineToken> + '_ {
    Tokens { text, at: 0 }
}

struct Tokens<'a> {
    text: &'a [u16],
    at: usize,
}
impl Tokens<'_> {
    /// The unit there, if it is ASCII.
    fn ascii(&self, at: usize) -> Option<u8> {
        self.text.get(at).and_then(|&unit| u8::try_from(unit).ok())
    }
    /// Move past digits. False if there are none.
    fn digits(&mut self) -> bool {
        let rest = self.text[self.at..].iter();
        let count = rest.take_while(|unit| matches!(unit, 48..=57)).count();
        self.at += count;
        count > 0
    }
    /// Move past one of the units if digits follow it, with a sign in between if allowed.
    fn part(&mut self, starts: &[u8], signed: bool) {
        let start = self.at;
        if self.ascii(start).is_none_or(|unit| !starts.contains(&unit)) {
            return;
        }
        let sign = signed && matches!(self.ascii(start + 1), Some(b'+' | b'-'));
        self.at += 1 + usize::from(sign);
        if !self.digits() {
            self.at = start;
        }
    }
    fn number(&mut self) -> bool {
        let start = self.at;
        self.at += usize::from(self.ascii(start) == Some(b'-'));
        if !self.digits() {
            self.at = start;
            return false;
        }
        self.part(b".", false);
        self.part(b"eE", true);
        true
    }
    fn string(&mut self) {
        self.at += 1;
        while let Some(&unit) = self.text.get(self.at) {
            self.at += if unit == 0x5c { 2 } else { 1 };
            if unit == 0x22 {
                break;
            }
        }
        self.at = self.at.min(self.text.len());
    }
    fn keyword(&mut self) -> Option<LineTokenKind> {
        let rest = &self.text[self.at..];
        let (word, kind) = [
            ("true", LineTokenKind::Boolean),
            ("false", LineTokenKind::Boolean),
            ("null", LineTokenKind::Null),
        ]
        .into_iter()
        .find(|(word, _)| {
            let mut units = rest.iter().copied();
            word.encode_utf16().all(|unit| units.next() == Some(unit))
        })?;
        self.at += word.len();
        Some(kind)
    }
}
impl Iterator for Tokens<'_> {
    type Item = LineToken;

    fn next(&mut self) -> Option<LineToken> {
        while self.at < self.text.len() {
            let start = self.at;
            let punctuation = match self.ascii(start) {
                Some(b'"') => {
                    self.string();
                    // The formatter writes a colon right after every name, and nowhere else.
                    let kind = if self.ascii(self.at) == Some(b':') {
                        LineTokenKind::Key
                    } else {
                        LineTokenKind::String
                    };
                    let range = start..self.at;
                    return Some(LineToken { kind, range });
                }
                Some(b'{' | b'}') => Some(LineTokenKind::Brace),
                Some(b'[' | b']') => Some(LineTokenKind::Bracket),
                Some(b':') => Some(LineTokenKind::Colon),
                Some(b',') => Some(LineTokenKind::Comma),
                _ => None,
            };
            let kind = if punctuation.is_some() {
                self.at += 1;
                punctuation
            } else if self.number() {
                Some(LineTokenKind::Number)
            } else {
                self.keyword()
            };
            if let Some(kind) = kind {
                let range = start..self.at;
                return Some(LineToken { kind, range });
            }
            self.at += 1;
        }
        None
    }
}
