//! From a pattern to instructions, in one pass.
//!
//! Instructions are written in the order of the pattern. A quantifier or an alternative
//! goes in front of what it applies to, which works because targets are relative.

use super::units::{add_others, Folds, Range, Set, DIGIT, NEWLINE, SPACE, WORD};
use super::{names, Insn, Loop, Regex, MAX_NESTING, UNBOUNDED};
use crate::bounds::{check_limit, push};
use crate::{CoreError, Resource};
use std::collections::HashMap;

/// Longest pattern. V8 has no fixed length: it refuses some patterns of 32,768 units when
/// they first run, and accepts others of this length.
const MAX_PATTERN: usize = 1 << 18;
/// Most capture groups, as in V8.
const MAX_GROUPS: u32 = 32767;

impl Regex {
    /// Compile a pattern as `new RegExp(pattern, ignore_case ? 'gi' : 'g')` does.
    pub(crate) fn new(pattern: &[u16], ignore_case: bool) -> Result<Self, CoreError> {
        if pattern.len() > MAX_PATTERN {
            return fail("Regular expression too large");
        }
        let (total, named) = scan(pattern);
        let flags = Flags {
            ignore_case,
            multiline: false,
            dot_all: false,
        };
        let mut parser = Parser {
            pattern,
            at: 0,
            total,
            named,
            flags,
            frames: Vec::new(),
            regex: Regex::default(),
            jumps: Vec::new(),
            terms: Vec::new(),
            folds: None,
            names: HashMap::new(),
            taken: Vec::new(),
            here: Vec::new(),
            elsewhere: Vec::new(),
        };
        parser.enter(Kind::Plain, flags)?;
        parser.pattern()?;
        Ok(parser.regex)
    }
}

fn fail<T>(reason: &str) -> Result<T, CoreError> {
    Err(CoreError::InvalidPattern(reason.into()))
}

/// Count the capture groups, and see whether any has a name.
fn scan(pattern: &[u16]) -> (u32, bool) {
    let (mut groups, mut named, mut class) = (0, false, false);
    let mut at = 0;
    while let Some(&unit) = pattern.get(at) {
        at += 1;
        match byte(unit) {
            b'\\' => at += 1,
            b']' => class = false,
            b'[' => class = true,
            b'(' if !class => match pattern[at..] {
                [63, 60, ref rest @ ..] if !matches!(rest.first(), Some(0x3d | 0x21)) => {
                    groups += 1;
                    named = true;
                }
                [63, ..] => {}
                _ => groups += 1,
            },
            _ => {}
        }
    }
    (groups, named)
}

/// A unit for comparing with syntax, which is ASCII.
fn byte(unit: u16) -> u8 {
    u8::try_from(unit).unwrap_or(u8::MAX)
}

#[derive(Debug, Clone, Copy)]
struct Flags {
    ignore_case: bool,
    multiline: bool,
    dot_all: bool,
}
#[derive(Debug, Clone, Copy)]
enum Kind {
    Plain,
    Capture { group: u32, name: Option<u32> },
    Look { back: bool },
}
/// An open group, or the whole pattern.
struct Frame {
    kind: Kind,
    /// To restore after it.
    flags: Flags,
    /// Whether it is matched from its end, as inside a lookbehind.
    back: bool,
    /// Its first instruction.
    start: usize,
    /// Capture groups before it.
    groups: u32,
    /// The current alternative's first instruction.
    alternative: usize,
    /// Whether it can take any unit.
    takes: bool,
    /// Where its part of the parser's lists begins.
    jumps: usize,
    terms: usize,
    here: usize,
    elsewhere: usize,
}
/// Something a quantifier may follow.
struct Term {
    start: usize,
    groups: u32,
    takes: bool,
    repeatable: bool,
}

struct Parser<'a> {
    pattern: &'a [u16],
    at: usize,
    /// Capture groups in the whole pattern.
    total: u32,
    /// Whether any group has a name, which makes `\k` a reference.
    named: bool,
    flags: Flags,
    frames: Vec<Frame>,
    regex: Regex,
    /// Ends of alternatives, whose jumps wait for the end of the group.
    jumps: Vec<usize>,
    /// Where each term starts, in alternatives to be reversed.
    terms: Vec<usize>,
    folds: Option<Folds>,
    names: HashMap<Vec<char>, u32>,
    /// How often each name is in `here`, where a further group must not have it.
    taken: Vec<u32>,
    /// Names of closed groups that can match together with what follows.
    here: Vec<u32>,
    /// Names in earlier alternatives of open groups. They count again after the group.
    elsewhere: Vec<u32>,
}
impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.pattern.get(self.at).map(|&unit| byte(unit))
    }
    fn next(&mut self) -> Option<u16> {
        let unit = self.pattern.get(self.at).copied();
        self.at += usize::from(unit.is_some());
        unit
    }
    fn skip(&mut self, text: &[u8]) -> bool {
        let rest = self.pattern[self.at..].iter().map(|&unit| byte(unit));
        let found = rest.take(text.len()).eq(text.iter().copied());
        self.at += if found { text.len() } else { 0 };
        found
    }
    fn emit(&mut self, insn: Insn) -> Result<(), CoreError> {
        push(&mut self.regex.insns, insn)
    }
    fn insert(&mut self, at: usize, insn: Insn) -> Result<(), CoreError> {
        self.emit(insn)?;
        self.regex.insns[at..].rotate_right(1);
        Ok(())
    }
    fn len(&self) -> usize {
        self.regex.insns.len()
    }
    fn is_back(&self) -> bool {
        self.frames.last().is_some_and(|frame| frame.back)
    }

    fn pattern(&mut self) -> Result<(), CoreError> {
        while let Some(unit) = self.next() {
            let (start, groups) = (self.len(), self.regex.groups);
            let mut term = Term {
                start,
                groups,
                takes: true,
                repeatable: true,
            };
            match byte(unit) {
                b'(' => {
                    self.open()?;
                    continue;
                }
                b')' if self.frames.len() == 1 => return fail("Unmatched ')'"),
                b')' => term = self.close()?,
                b'|' => {
                    self.alternative()?;
                    continue;
                }
                b'^' | b'$' => {
                    let multiline = self.flags.multiline;
                    self.assertion(if unit == 0x5e {
                        Insn::Start { multiline }
                    } else {
                        Insn::End { multiline }
                    })?;
                    continue;
                }
                b'*' | b'+' | b'?' => return fail("Nothing to repeat"),
                b'{' if self.braces().is_some() => return fail("Nothing to repeat"),
                b'.' if self.flags.dot_all => self.class(&[], true)?,
                b'.' => self.class(NEWLINE, true)?,
                b'[' => self.brackets()?,
                b'\\' => match self.peek() {
                    None => return fail("\\ at end of pattern"),
                    Some(letter @ (b'b' | b'B')) => {
                        self.at += 1;
                        let negate = letter == b'B';
                        self.assertion(Insn::Word { negate })?;
                        continue;
                    }
                    Some(b'1'..=b'9') if self.back_reference()? => {}
                    Some(b'k') if self.named => {
                        self.at += 1;
                        if !self.skip(b"<") {
                            return fail("Invalid named reference");
                        }
                        let name = self.name()?;
                        let ignore_case = self.flags.ignore_case;
                        self.emit(Insn::Named { name, ignore_case })?;
                    }
                    Some(letter) => match class_escape(letter) {
                        Some((ranges, negate)) => {
                            self.at += 1;
                            self.class(ranges, negate)?;
                        }
                        None => {
                            let unit = self.escape(false)?;
                            self.literal(unit)?;
                        }
                    },
                },
                _ => self.literal(unit)?,
            }
            self.quantifier(&mut term)?;
            if let Some(frame) = self.frames.last_mut() {
                frame.takes |= term.takes;
                if frame.back {
                    push(&mut self.terms, term.start)?;
                }
            }
        }
        if self.frames.len() > 1 {
            return fail("Unterminated group");
        }
        self.finish(0)?;
        if self.regex.names.iter().any(Vec::is_empty) {
            return fail("Invalid named capture referenced");
        }
        self.emit(Insn::Goal)
    }

    /// Something that takes no unit and cannot be repeated.
    fn assertion(&mut self, insn: Insn) -> Result<(), CoreError> {
        if self.is_back() {
            push(&mut self.terms, self.regex.insns.len())?;
        }
        self.emit(insn)
    }

    fn literal(&mut self, unit: u16) -> Result<(), CoreError> {
        if !self.flags.ignore_case {
            return self.emit(Insn::Unit(unit));
        }
        let mut same = Vec::new();
        push(&mut same, (unit, unit))?;
        self.folds()?.close(&mut same)?;
        let mut variants = [unit; 4];
        let units = same.iter().flat_map(|&(first, last)| first..=last);
        for (slot, unit) in variants.iter_mut().zip(units) {
            *slot = unit;
        }
        self.emit(if variants == [unit; 4] {
            Insn::Unit(unit)
        } else {
            Insn::Variants(variants)
        })
    }

    fn folds(&mut self) -> Result<&Folds, CoreError> {
        Ok(match self.folds.take() {
            Some(folds) => self.folds.insert(folds),
            None => self.folds.insert(Folds::new()?),
        })
    }

    fn class(&mut self, ranges: &[Range], negate: bool) -> Result<(), CoreError> {
        let mut copy = Vec::new();
        for &range in ranges {
            push(&mut copy, range)?;
        }
        self.set(copy, negate)
    }

    fn set(&mut self, ranges: Vec<Range>, negate: bool) -> Result<(), CoreError> {
        let index = self.regex.sets.len() as u32;
        push(&mut self.regex.sets, Set::new(ranges, negate)?)?;
        self.emit(Insn::Set(index))
    }

    /// `[…]`, after its opening bracket.
    fn brackets(&mut self) -> Result<(), CoreError> {
        let negate = self.skip(b"^");
        let mut ranges = Vec::new();
        loop {
            if self.skip(b"]") {
                break;
            }
            let first = self.class_atom(&mut ranges)?;
            if !self.skip(b"-") {
                if let Some(unit) = first {
                    push(&mut ranges, (unit, unit))?;
                }
                continue;
            }
            let last = match self.peek() {
                Some(b']') => None,
                _ => self.class_atom(&mut ranges)?,
            };
            if let (Some(first), Some(last)) = (first, last) {
                if first > last {
                    return fail("Range out of order in character class");
                }
                push(&mut ranges, (first, last))?;
                continue;
            }
            for unit in [first, Some(0x2d), last].into_iter().flatten() {
                push(&mut ranges, (unit, unit))?;
            }
        }
        if self.flags.ignore_case {
            self.folds()?.close(&mut ranges)?;
        }
        self.set(ranges, negate)
    }

    /// One unit in brackets, or nothing after adding a class such as `\d`.
    fn class_atom(&mut self, ranges: &mut Vec<Range>) -> Result<Option<u16>, CoreError> {
        match self.next() {
            None => fail("Unterminated character class"),
            Some(0x5c) => match self.peek() {
                None => fail("\\ at end of pattern"),
                Some(b'b') => {
                    self.at += 1;
                    Ok(Some(8))
                }
                Some(letter) => {
                    let Some((class, negate)) = class_escape(letter) else {
                        return self.escape(true).map(Some);
                    };
                    self.at += 1;
                    if negate {
                        add_others(ranges, class)?;
                    } else {
                        for &range in class {
                            push(ranges, range)?;
                        }
                    }
                    Ok(None)
                }
            },
            unit => Ok(unit),
        }
    }

    /// The unit an escape stands for, after the backslash.
    fn escape(&mut self, in_class: bool) -> Result<u16, CoreError> {
        let Some(unit) = self.next() else {
            return fail("\\ at end of pattern");
        };
        Ok(match byte(unit) {
            b'f' => 0x0c,
            b'n' => 0x0a,
            b'r' => 0x0d,
            b't' => 0x09,
            b'v' => 0x0b,
            b'c' => match self.peek() {
                Some(control)
                    if control.is_ascii_alphabetic()
                        || in_class && (control.is_ascii_digit() || control == b'_') =>
                {
                    self.at += 1;
                    u16::from(control & 0x1f)
                }
                _ => {
                    // The backslash stands for itself, and the letter comes next.
                    self.at -= 1;
                    0x5c
                }
            },
            digit @ b'0'..=b'7' => {
                let mut value = u16::from(digit - b'0');
                for _ in 0..2 {
                    if let Some(digit @ b'0'..=b'7') = self.peek().filter(|_| value < 32) {
                        self.at += 1;
                        value = value * 8 + u16::from(digit - b'0');
                    }
                }
                value
            }
            b'x' => self.hex(2).unwrap_or(unit),
            b'u' => self.hex(4).unwrap_or(unit),
            b'k' if self.named => return fail("Invalid escape"),
            _ => unit,
        })
    }

    /// Exactly this many hexadecimal digits, or nothing.
    fn hex(&mut self, digits: usize) -> Option<u16> {
        let digits = self.pattern.get(self.at..self.at + digits)?;
        let value = digits.iter().try_fold(0, |value, &unit| {
            let digit = char::from(byte(unit)).to_digit(16)? as u16;
            Some(value << 4 | digit)
        })?;
        self.at += digits.len();
        Some(value)
    }

    /// `\1` and so on, after the backslash, unless there are fewer groups.
    fn back_reference(&mut self) -> Result<bool, CoreError> {
        let start = self.at;
        let group = self.number().unwrap_or(0);
        if group > self.total.min(MAX_GROUPS) {
            self.at = start;
            return Ok(false);
        }
        self.emit(Insn::Back {
            group: group - 1,
            ignore_case: self.flags.ignore_case,
        })?;
        Ok(true)
    }

    /// Digits, taken for [`UNBOUNDED`] when they are too many.
    fn number(&mut self) -> Option<u32> {
        let mut number = None;
        while let Some(digit @ b'0'..=b'9') = self.peek() {
            self.at += 1;
            let value = number.unwrap_or(0u32).saturating_mul(10);
            number = Some(value.saturating_add(u32::from(digit - b'0')).min(UNBOUNDED));
        }
        number
    }

    /// `{1}`, `{1,}` or `{1,2}` after the opening brace, or nothing.
    fn braces(&mut self) -> Option<(u32, u32)> {
        let start = self.at;
        let range = self.number().and_then(|min| {
            let max = if self.skip(b",") {
                self.number().unwrap_or(UNBOUNDED)
            } else {
                min
            };
            self.skip(b"}").then_some((min, max))
        });
        if range.is_none() {
            self.at = start;
        }
        range
    }

    /// Apply a quantifier to the term, if one follows.
    fn quantifier(&mut self, term: &mut Term) -> Result<(), CoreError> {
        let start = self.at;
        let range = match self.next().map(byte) {
            Some(b'*') => Some((0, UNBOUNDED)),
            Some(b'+') => Some((1, UNBOUNDED)),
            Some(b'?') => Some((0, 1)),
            Some(b'{') => self.braces(),
            _ => None,
        };
        let Some((min, max)) = range else {
            self.at = start;
            return Ok(());
        };
        if min > max {
            return fail("numbers out of order in {} quantifier");
        }
        let greedy = !self.skip(b"?");
        if !term.repeatable {
            return fail("Invalid quantifier");
        }
        if max == 0 || min == 0 && !term.takes {
            self.regex.insns.truncate(term.start);
            term.takes = false;
        }
        if max == 0 || !term.takes || (min, max) == (1, 1) {
            // Repeating what takes nothing gets no further than doing it once.
            return Ok(());
        }
        let body = self.len() - term.start;
        if body == 1 && self.regex.insns[term.start].takes_one_unit() {
            return self.insert(term.start, Insn::Repeat { min, max, greedy });
        }
        let resets = term.groups < self.regex.groups;
        let again = body as u32 + 1 + u32::from(resets);
        if resets {
            self.insert(term.start, Insn::Reset(term.groups, self.regex.groups))?;
        }
        let id = self.regex.loops;
        self.regex.loops += 1;
        self.insert(
            term.start,
            Insn::Loop(Loop {
                id,
                min,
                max,
                greedy,
                exit: again + 1,
            }),
        )?;
        self.emit(Insn::Again(again))
    }

    /// A group, after its opening parenthesis.
    fn open(&mut self) -> Result<(), CoreError> {
        let outer = self.flags;
        if !self.skip(b"?") {
            return self.capture(false);
        }
        for (text, back, negate) in [
            (&b"="[..], false, false),
            (b"!", false, true),
            (b"<=", true, false),
            (b"<!", true, true),
        ] {
            if self.skip(text) {
                self.enter(Kind::Look { back }, outer)?;
                let next = 0;
                self.emit(Insn::Look { back, negate, next })?;
                self.begin();
                return Ok(());
            }
        }
        if self.skip(b"<") {
            return self.capture(true);
        }
        let (mut on, mut seen) = (true, [false; 3]);
        loop {
            let (flag, seen) = match self.next().map(byte) {
                Some(b'-') if on => {
                    on = false;
                    continue;
                }
                Some(b'-') => return fail("Multiple dashes in flag group"),
                Some(b'i') => (&mut self.flags.ignore_case, &mut seen[0]),
                Some(b'm') => (&mut self.flags.multiline, &mut seen[1]),
                Some(b's') => (&mut self.flags.dot_all, &mut seen[2]),
                Some(b':') if on || seen.contains(&true) => break,
                Some(b':') => return fail("Invalid flag group"),
                _ => return fail("Invalid group"),
            };
            if std::mem::replace(seen, true) {
                return fail("Repeated flag in flag group");
            }
            *flag = on;
        }
        self.enter(Kind::Plain, outer)
    }

    fn capture(&mut self, named: bool) -> Result<(), CoreError> {
        let group = self.regex.groups;
        if group == MAX_GROUPS {
            return fail("Too many captures");
        }
        let name = if named { Some(self.name()?) } else { None };
        if let Some(name) = name {
            push(&mut self.regex.names[name as usize], group)?;
        }
        self.enter(Kind::Capture { group, name }, self.flags)?;
        self.regex.groups += 1;
        self.emit(Insn::Open(group))?;
        self.begin();
        Ok(())
    }

    fn enter(&mut self, kind: Kind, flags: Flags) -> Result<(), CoreError> {
        check_limit(Resource::Depth, MAX_NESTING, self.frames.len())?;
        let back = match kind {
            Kind::Look { back } => back,
            _ => self.is_back(),
        };
        let frame = Frame {
            kind,
            flags,
            back,
            start: self.len(),
            groups: self.regex.groups,
            alternative: self.len(),
            takes: false,
            jumps: self.jumps.len(),
            terms: self.terms.len(),
            here: self.here.len(),
            elsewhere: self.elsewhere.len(),
        };
        push(&mut self.frames, frame)
    }
    /// Start an alternative of the innermost group at the next instruction.
    fn begin(&mut self) {
        let start = self.len();
        if let Some(frame) = self.frames.last_mut() {
            frame.alternative = start;
        }
    }

    /// End an alternative that another follows.
    fn alternative(&mut self) -> Result<(), CoreError> {
        let Some(frame) = self.frames.last() else {
            return Ok(());
        };
        let (start, terms, here) = (frame.alternative, frame.terms, frame.here);
        self.reverse(start, terms)?;
        let second = (self.len() - start) as u32 + 2;
        self.insert(start, Insn::Split(second))?;
        push(&mut self.jumps, self.regex.insns.len())?;
        self.emit(Insn::Jump(0))?;
        for index in here..self.here.len() {
            let name = self.here[index];
            self.taken[name as usize] -= 1;
            push(&mut self.elsewhere, name)?;
        }
        self.here.truncate(here);
        self.begin();
        Ok(())
    }

    /// End the innermost group's alternatives, whose lists begin as given.
    fn finish(&mut self, jumps: usize) -> Result<(), CoreError> {
        let Some(frame) = self.frames.last() else {
            return Ok(());
        };
        let (start, terms, elsewhere) = (frame.alternative, frame.terms, frame.elsewhere);
        self.reverse(start, terms)?;
        let end = self.len();
        for &jump in &self.jumps[jumps..] {
            self.regex.insns[jump] = Insn::Jump((end - jump) as u32);
        }
        self.jumps.truncate(jumps);
        for index in elsewhere..self.elsewhere.len() {
            let name = self.elsewhere[index];
            self.taken[name as usize] += 1;
            push(&mut self.here, name)?;
        }
        self.elsewhere.truncate(elsewhere);
        Ok(())
    }

    /// Put an alternative's terms in the order they are matched in, which is the opposite
    /// inside a lookbehind.
    fn reverse(&mut self, start: usize, terms: usize) -> Result<(), CoreError> {
        let mut reversed = Vec::new();
        let mut end = self.len();
        for &term in self.terms[terms..].iter().rev() {
            for &insn in &self.regex.insns[term..end] {
                push(&mut reversed, insn)?;
            }
            end = term;
        }
        if !reversed.is_empty() {
            self.regex.insns[start..].copy_from_slice(&reversed);
        }
        self.terms.truncate(terms);
        Ok(())
    }

    /// End the innermost group, at its closing parenthesis.
    fn close(&mut self) -> Result<Term, CoreError> {
        let jumps = self.frames.last().map_or(0, |frame| frame.jumps);
        self.finish(jumps)?;
        let Some(frame) = self.frames.pop() else {
            return fail("Unmatched ')'");
        };
        self.flags = frame.flags;
        let mut term = Term {
            start: frame.start,
            groups: frame.groups,
            takes: frame.takes,
            repeatable: true,
        };
        match frame.kind {
            Kind::Plain => {}
            Kind::Capture { group, name } => {
                self.emit(Insn::Close(group))?;
                if let Some(name) = name {
                    let taken = &mut self.taken[name as usize];
                    if *taken > 0 {
                        return fail("Duplicate capture group name");
                    }
                    *taken = 1;
                    push(&mut self.here, name)?;
                }
            }
            Kind::Look { back } => {
                self.emit(Insn::Goal)?;
                let distance = (self.len() - frame.start) as u32;
                if let Insn::Look { next, .. } = &mut self.regex.insns[frame.start] {
                    *next = distance;
                }
                term.takes = false;
                term.repeatable = !back;
            }
        }
        Ok(term)
    }

    /// A group's name after `<`, up to and with `>`, as a number.
    fn name(&mut self) -> Result<u32, CoreError> {
        const INVALID: &str = "Invalid capture group name";
        let mut name = Vec::new();
        loop {
            let escaped = self.skip(b"\\u");
            let next = if escaped {
                match self.code_point() {
                    Some(point) => point,
                    None => return fail("Invalid Unicode escape"),
                }
            } else {
                match char::decode_utf16(self.pattern[self.at..].iter().copied()).next() {
                    Some(Ok(char)) => {
                        self.at += char.len_utf16();
                        char.into()
                    }
                    _ => return fail(INVALID),
                }
            };
            let table = if name.is_empty() {
                names::START
            } else {
                names::CONTINUE
            };
            let after = table.partition_point(|&(first, _)| first <= next);
            let known = after > 0 && table[after - 1].1 >= next;
            let extra = matches!(next, 0x24 | 0x5f);
            match char::from_u32(next) {
                Some(char) if known || extra => push(&mut name, char)?,
                Some('>') if !name.is_empty() => break,
                _ => return fail(INVALID),
            }
        }
        if let Some(&known) = self.names.get(&name) {
            return Ok(known);
        }
        let number = self.regex.names.len() as u32;
        push(&mut self.regex.names, Vec::new())?;
        push(&mut self.taken, 0)?;
        self.names
            .try_reserve(1)
            .map_err(|_| CoreError::Allocation)?;
        self.names.insert(name, number);
        Ok(number)
    }

    /// The character an escape in a name stands for, after `\u`.
    fn code_point(&mut self) -> Option<u32> {
        if self.skip(b"{") {
            let mut value = None;
            while !self.skip(b"}") {
                let digit = char::from(byte(self.next()?)).to_digit(16)?;
                value = Some(value.unwrap_or(0) << 4 | digit).filter(|&v| v <= 0x10_ffff);
                value?;
            }
            return value;
        }
        let first = self.hex(4)?;
        let start = self.at;
        if self.skip(b"\\u") {
            let pair = self.hex(4).map(|second| [first, second]);
            if let Some(Ok(char)) = pair.and_then(|pair| char::decode_utf16(pair).next()) {
                if char.len_utf16() == 2 {
                    return Some(char.into());
                }
            }
            self.at = start;
        }
        Some(first.into())
    }
}

/// The class an escape stands for, and whether it is everything else.
fn class_escape(letter: u8) -> Option<(&'static [Range], bool)> {
    let ranges = match letter.to_ascii_lowercase() {
        b'd' => DIGIT,
        b's' => SPACE,
        b'w' => WORD,
        _ => return None,
    };
    Some((ranges, letter.is_ascii_uppercase()))
}
