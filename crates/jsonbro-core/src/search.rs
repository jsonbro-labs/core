//! Finding text in a formatted document, line by line.
//!
//! A match never crosses a line. It is addressed by its line and by where it is on it,
//! which stays meaningful whether or not a line is on view.

use crate::bounds::push;
use crate::regex::{Matcher, Regex};
use crate::{CoreError, FormattedDocument, JsString, SearchOptions, SearchScope};
use std::ops::Range;

/// One match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    /// Zero-based formatted line, which may be one that only closes a bracket.
    pub line: usize,
    /// UTF-16 units of the line's text. When case is ignored for plain text, they count
    /// in the lowercase line, which `İ` makes longer than the line itself.
    pub range: Range<usize>,
}
/// What a search found, in document order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchResult {
    /// The matches, up to the limit.
    pub matches: Vec<SearchMatch>,
    /// Whether the limit was reached. There may or may not be further matches.
    pub truncated: bool,
}

impl FormattedDocument {
    /// Find every occurrence of a text or regular expression, without overlaps.
    ///
    /// A regular expression has JavaScript's syntax and meaning without the `u` flag.
    /// It fails with [`CoreError::InvalidPattern`], holding JavaScript's reason, when it
    /// cannot be compiled. Empty matches are left out, and an empty term finds nothing.
    pub fn search(
        &self,
        term: &JsString,
        options: &SearchOptions,
    ) -> Result<SearchResult, CoreError> {
        let mut result = SearchResult::default();
        if term.is_empty() {
            return Ok(result);
        }
        let regex = if options.regex {
            Some(Regex::new(term.units(), !options.match_case)?)
        } else {
            None
        };
        let lower = !options.match_case && !options.regex;
        let (mut needle, mut lowered) = (Vec::new(), Vec::new());
        if lower {
            lowercase(term.units(), &mut needle)?;
        }
        let mut finder = match &regex {
            Some(regex) => Finder::Regex(Matcher::new(regex, options.max_work)?),
            None => Finder::plain(if lower { &needle } else { term.units() })?,
        };
        for line in 0..self.line_count() {
            let text = &self.text().units()[self.line_span(line)];
            let subject = if lower {
                lowercase(text, &mut lowered)?;
                &lowered
            } else {
                text
            };
            let mut pieces = Pieces { text, at: 0 };
            let mut piece = pieces.next();
            let mut from = 0;
            while let Some(range) = finder.find(subject, from)? {
                from = range.end.max(range.start + 1);
                if range.is_empty() {
                    continue;
                }
                if options.scope != SearchScope::All {
                    // Matches and pieces are both in order, so neither goes back.
                    while piece.as_ref().is_some_and(|(it, _)| it.end < range.end) {
                        piece = pieces.next();
                    }
                    let within = piece.as_ref().filter(|(it, _)| it.start <= range.start);
                    if within.is_none_or(|&(_, scope)| scope != options.scope) {
                        continue;
                    }
                }
                if result.matches.len() < options.max_matches {
                    push(&mut result.matches, SearchMatch { line, range })?;
                }
                if result.matches.len() >= options.max_matches {
                    result.truncated = true;
                    return Ok(result);
                }
            }
        }
        Ok(result)
    }
}

enum Finder<'a> {
    Plain {
        needle: &'a [u16],
        /// For each start of the needle, the length of the longest shorter start that it
        /// also ends with. After a mismatch, that much is known to match already.
        borders: Vec<usize>,
    },
    Regex(Matcher<'a>),
}
impl<'a> Finder<'a> {
    fn plain(needle: &'a [u16]) -> Result<Self, CoreError> {
        let mut borders = Vec::new();
        push(&mut borders, 0)?;
        let mut matched = 0;
        for &unit in &needle[1..] {
            matched = advance(needle, &borders, matched, unit);
            push(&mut borders, matched)?;
        }
        Ok(Self::Plain { needle, borders })
    }
    fn find(&mut self, text: &[u16], from: usize) -> Result<Option<Range<usize>>, CoreError> {
        let (needle, borders) = match self {
            Self::Plain { needle, borders } => (*needle, borders),
            Self::Regex(matcher) => return matcher.find(text, from),
        };
        let mut matched = 0;
        for (at, &unit) in text.iter().enumerate().skip(from) {
            matched = advance(needle, borders, matched, unit);
            if matched == needle.len() {
                return Ok(Some(at + 1 - matched..at + 1));
            }
        }
        Ok(None)
    }
}
/// How much of the needle matches after one more unit, when `matched` did before it.
fn advance(needle: &[u16], borders: &[usize], mut matched: usize, unit: u16) -> usize {
    while matched > 0 && needle[matched] != unit {
        matched = borders[matched - 1];
    }
    matched + usize::from(needle[matched] == unit)
}

/// The names and values on a formatted line, in order. Punctuation belongs to neither.
struct Pieces<'a> {
    text: &'a [u16],
    at: usize,
}
impl Pieces<'_> {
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
        let next = |at: usize| self.text.get(at).and_then(|&unit| u8::try_from(unit).ok());
        if next(start).is_none_or(|unit| !starts.contains(&unit)) {
            return;
        }
        let sign = signed && matches!(next(start + 1), Some(b'+' | b'-'));
        self.at += 1 + usize::from(sign);
        if !self.digits() {
            self.at = start;
        }
    }
    fn number(&mut self) -> bool {
        let start = self.at;
        self.at += usize::from(self.text[start] == 0x2d);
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
    fn keyword(&mut self) -> bool {
        let rest = &self.text[self.at..];
        let found = ["true", "false", "null"].into_iter().find(|word| {
            let mut units = rest.iter().copied();
            word.encode_utf16().all(|unit| units.next() == Some(unit))
        });
        self.at += found.map_or(0, str::len);
        found.is_some()
    }
}
impl Iterator for Pieces<'_> {
    type Item = (Range<usize>, SearchScope);

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(&unit) = self.text.get(self.at) {
            let start = self.at;
            if unit == 0x22 {
                self.string();
                let is_key = self.text.get(self.at) == Some(&0x3a);
                let scope = if is_key {
                    SearchScope::Keys
                } else {
                    SearchScope::Values
                };
                return Some((start..self.at, scope));
            }
            if self.number() || self.keyword() {
                return Some((start..self.at, SearchScope::Values));
            }
            self.at += 1;
        }
        None
    }
}

/// Replace `out` with the lowercase text, as JavaScript's `toLowerCase` gives it.
fn lowercase(units: &[u16], out: &mut Vec<u16>) -> Result<(), CoreError> {
    const STAND_IN: char = char::REPLACEMENT_CHARACTER;
    const SIGMA: u16 = 0x3a3;
    out.clear();
    out.try_reserve(units.len())
        .map_err(|_| CoreError::Allocation)?;
    if !units.contains(&SIGMA) {
        for next in char::decode_utf16(units.iter().copied()) {
            match next {
                Ok(char) if char.is_ascii() => {
                    push(out, char.to_ascii_lowercase() as u16)?;
                }
                Ok(char) => {
                    for char in char.to_lowercase() {
                        for &unit in char.encode_utf16(&mut [0; 2]).iter() {
                            push(out, unit)?;
                        }
                    }
                }
                Err(lone) => push(out, lone.unpaired_surrogate())?,
            }
        }
        return Ok(());
    }
    // What a sigma becomes depends on the letters around it, which `str` looks at.
    // A stand-in, which has no case either, keeps the place of each isolated surrogate.
    let mut text = String::new();
    text.try_reserve(units.len().saturating_mul(3))
        .map_err(|_| CoreError::Allocation)?;
    text.extend(char::decode_utf16(units.iter().copied()).map(|next| next.unwrap_or(STAND_IN)));
    let mut stood_in = char::decode_utf16(units.iter().copied()).filter_map(|next| match next {
        Ok(STAND_IN) => Some(STAND_IN as u16),
        Ok(_) => None,
        Err(lone) => Some(lone.unpaired_surrogate()),
    });
    for char in text.to_lowercase().chars() {
        if char == STAND_IN {
            push(out, stood_in.next().unwrap_or(STAND_IN as u16))?;
            continue;
        }
        for &unit in char.encode_utf16(&mut [0; 2]).iter() {
            push(out, unit)?;
        }
    }
    Ok(())
}
