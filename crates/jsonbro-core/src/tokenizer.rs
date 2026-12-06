//! Tolerant, iterative scanning in original UTF-16 coordinates.

use crate::{
    CoordinateSpace, CoreError, JsString, Limits, Position, Repair, RepairKind, Resource,
    ResourceLimit, Scalar, Severity, Span, Token, TokenKind,
};

/// A complete lexical scan, including one end-of-input token.
#[derive(Debug, Clone, PartialEq)]
pub struct Tokenization {
    /// Tokens in source order, with EOF last.
    pub tokens: Vec<Token>,
    /// Lexical repairs in emission order, without parser-level sorting.
    pub repairs: Vec<Repair>,
    /// Zero-based UTF-16 offsets of line starts, beginning with zero.
    pub line_starts: Vec<usize>,
}

/// Scan UTF-16 input without replacing isolated surrogates.
///
/// Limits apply to input code units, all emitted tokens (including EOF), and
/// lexical repairs. Exceeding a bound returns a typed error instead of partial
/// output. LF alone records a line break; CR is whitespace without a new line.
/// Trivia is discarded, with comment removal reported as lexical repairs.
pub fn tokenize_utf16(input: &[u16], limits: &Limits) -> Result<Tokenization, CoreError> {
    let mut scanner = Scanner::new(input, limits)?;
    let mut tokens = Vec::new();
    loop {
        let token = scanner.next_token()?;
        let eof = token.kind == TokenKind::Eof;
        push(&mut tokens, token)?;
        if eof {
            let (repairs, line_starts) = scanner.into_parts();
            return Ok(Tokenization {
                tokens,
                repairs,
                line_starts,
            });
        }
    }
}

/// Incremental scanning lets the recovering parser stop before trailing input.
pub(crate) struct Scanner<'a> {
    input: &'a [u16],
    limits: &'a Limits,
    pos: usize,
    token_count: usize,
    repairs: Vec<Repair>,
    line_starts: Vec<usize>,
}

impl<'a> Scanner<'a> {
    pub(crate) fn new(input: &'a [u16], limits: &'a Limits) -> Result<Self, CoreError> {
        check_limit(Resource::Input, limits.max_input_units, input.len())?;
        let mut line_starts = Vec::new();
        push(&mut line_starts, 0)?;
        Ok(Self {
            input,
            limits,
            pos: 0,
            token_count: 0,
            repairs: Vec::new(),
            line_starts,
        })
    }

    pub(crate) fn into_parts(self) -> (Vec<Repair>, Vec<usize>) {
        (self.repairs, self.line_starts)
    }

    pub(crate) fn position_at(&self, offset: usize) -> Position {
        let index = self.line_starts.partition_point(|&start| start <= offset) - 1;
        Position {
            line: index + 1,
            column: offset - self.line_starts[index] + 1,
        }
    }

    pub(crate) fn report(
        &mut self,
        kind: RepairKind,
        severity: Severity,
        message: &[u16],
        offset: usize,
        length: usize,
    ) -> Result<(), CoreError> {
        let requested = self.repairs.len().checked_add(1);
        check_count(Resource::Repairs, self.limits.max_repairs, requested)?;
        let repair = Repair {
            kind,
            severity,
            message: copy_units(message)?,
            offset,
            length,
            position: self.position_at(offset),
            space: CoordinateSpace::Original,
        };
        push(&mut self.repairs, repair)
    }

    fn report_text(
        &mut self,
        kind: RepairKind,
        severity: Severity,
        message: &str,
        offset: usize,
        length: usize,
    ) -> Result<(), CoreError> {
        let message = encode(message)?;
        self.report(kind, severity, &message, offset, length)
    }

    pub(crate) fn next_token(&mut self) -> Result<Token, CoreError> {
        let requested = self.token_count.checked_add(1);
        check_count(Resource::Tokens, self.limits.max_tokens, requested)?;
        self.skip_trivia()?;
        let start = self.pos;
        let Some(&code) = self.input.get(start) else {
            self.token_count += 1;
            return Ok(self.token(TokenKind::Eof, start, None, None, false));
        };
        let punctuation = match code {
            123 => Some(TokenKind::Lbrace),
            125 => Some(TokenKind::Rbrace),
            91 => Some(TokenKind::Lbracket),
            93 => Some(TokenKind::Rbracket),
            58 => Some(TokenKind::Colon),
            44 => Some(TokenKind::Comma),
            _ => None,
        };
        let token = if let Some(kind) = punctuation {
            self.pos += 1;
            self.token(kind, start, None, None, false)
        } else if code == 34 || code == 39 {
            if code == 39 {
                self.report_text(
                    RepairKind::SingleQuotes,
                    Severity::Info,
                    "Single-quoted string rewritten with double quotes.",
                    start,
                    1,
                )?;
            }
            self.read_string(code)?
        } else if is_digit(code) || matches!(code, 43 | 45 | 46) {
            self.read_number()?
        } else if is_word_start(code) {
            self.read_word()?
        } else {
            self.pos += 1;
            self.token(
                TokenKind::Literal,
                start,
                Some(Scalar::Null),
                Some(copy_units(&self.input[start..self.pos])?),
                false,
            )
        };
        self.token_count += 1;
        Ok(token)
    }

    fn token(
        &self,
        kind: TokenKind,
        start: usize,
        value: Option<Scalar>,
        text: Option<JsString>,
        bare: bool,
    ) -> Token {
        Token {
            kind,
            span: Span {
                start,
                end: self.pos,
                space: CoordinateSpace::Original,
            },
            value,
            text,
            bare,
        }
    }

    fn newline(&mut self, offset: usize) -> Result<(), CoreError> {
        // offset is an existing input index, so offset + 1 is representable.
        push(&mut self.line_starts, offset + 1)
    }

    fn skip_trivia(&mut self) -> Result<(), CoreError> {
        while let Some(&code) = self.input.get(self.pos) {
            match code {
                10 => {
                    self.newline(self.pos)?;
                    self.pos += 1;
                }
                9 | 13 | 32 => self.pos += 1,
                47 if self.input.get(self.pos + 1) == Some(&47) => {
                    let start = self.pos;
                    while self.input.get(self.pos).is_some_and(|&c| c != 10) {
                        self.pos += 1;
                    }
                    self.report_text(
                        RepairKind::Comment,
                        Severity::Info,
                        "Comment removed; JSON has no comments.",
                        start,
                        self.pos - start,
                    )?;
                }
                47 if self.input.get(self.pos + 1) == Some(&42) => {
                    let start = self.pos;
                    self.pos += 2;
                    let mut closed = false;
                    while let Some(&c) = self.input.get(self.pos) {
                        if c == 10 {
                            self.newline(self.pos)?;
                        }
                        if c == 42 && self.input.get(self.pos + 1) == Some(&47) {
                            self.pos += 2;
                            closed = true;
                            break;
                        }
                        self.pos += 1;
                    }
                    self.report_text(
                        RepairKind::Comment,
                        Severity::Info,
                        if closed {
                            "Comment removed; JSON has no comments."
                        } else {
                            "Unterminated comment removed."
                        },
                        start,
                        self.pos - start,
                    )?;
                }
                _ => break,
            }
        }
        Ok(())
    }

    fn read_string(&mut self, quote: u16) -> Result<Token, CoreError> {
        let start = self.pos;
        self.pos += 1;
        let mut out = Vec::new();
        while let Some(&code) = self.input.get(self.pos) {
            if code == quote {
                self.pos += 1;
                return Ok(self.token(
                    TokenKind::String,
                    start,
                    Some(Scalar::String(JsString::from_units(out))),
                    None,
                    false,
                ));
            }
            if code == 10 {
                break;
            }
            self.pos += 1;
            if code == 92 {
                if let Some(decoded) = self.read_escape()? {
                    push(&mut out, decoded)?;
                }
            } else {
                push(&mut out, code)?;
            }
        }
        self.report_text(
            RepairKind::UnterminatedString,
            Severity::Warning,
            if self.pos < self.input.len() {
                "String was not closed before the end of the line; closed it there."
            } else {
                "String was not closed before the end of the document; closed it there."
            },
            start,
            self.pos - start,
        )?;
        Ok(self.token(
            TokenKind::String,
            start,
            Some(Scalar::String(JsString::from_units(out))),
            None,
            false,
        ))
    }

    fn read_escape(&mut self) -> Result<Option<u16>, CoreError> {
        let Some(&code) = self.input.get(self.pos) else {
            return Ok(None);
        };
        self.pos += 1;
        let decoded = match code {
            110 => 10,
            116 => 9,
            114 => 13,
            98 => 8,
            102 => 12,
            117 => {
                let hex = self.input.get(self.pos..).and_then(|tail| tail.get(..4));
                if let Some(hex) = hex.filter(|hex| hex.iter().all(|&c| hex_digit(c).is_some())) {
                    let mut value = 0;
                    for &c in hex {
                        // The preceding check establishes each digit's validity.
                        value = value * 16 + hex_digit(c).unwrap_or(0);
                    }
                    self.pos += 4;
                    value
                } else {
                    self.report_text(
                        RepairKind::UnexpectedToken,
                        Severity::Warning,
                        "Incomplete \\u escape; kept the characters as written.",
                        self.pos - 2,
                        2,
                    )?;
                    117
                }
            }
            10 => {
                self.newline(self.pos - 1)?;
                return Ok(None);
            }
            // Slash, backslash, quotes, and unknown escapes keep the code unit.
            _ => code,
        };
        Ok(Some(decoded))
    }

    fn read_number(&mut self) -> Result<Token, CoreError> {
        let start = self.pos;
        while self.input.get(self.pos).is_some_and(|&c| is_number_body(c)) {
            self.pos += 1;
        }
        let text = &self.input[start..self.pos];
        let mut ascii = String::new();
        ascii
            .try_reserve(text.len())
            .map_err(|_| CoreError::Allocation)?;
        for &c in text {
            ascii.push(char::from(c as u8));
        }
        // The scanner's alphabet excludes Rust-only spellings such as inf/NaN.
        // Rust decimal parsing accepts the same signed/dotted/exponent forms.
        let value = ascii.parse::<f64>().ok().filter(|v| v.is_finite());
        let scalar = if let Some(value) = value {
            let unsigned = ascii.strip_prefix('-').unwrap_or(&ascii);
            if ascii.starts_with('+') || unsigned.starts_with('.') || unsigned.ends_with('.') {
                let mut buffer = ryu_js::Buffer::new();
                let spelling = buffer.format(value);
                let message = message(&["Number \"", &ascii, "\" rewritten as ", spelling, "."])?;
                self.report(
                    RepairKind::NumberFormat,
                    Severity::Info,
                    &message,
                    start,
                    self.pos - start,
                )?;
            }
            Scalar::Number(value)
        } else {
            let message = message(&[
                "\"",
                &ascii,
                "\" is not a valid number; replaced it with null.",
            ])?;
            self.report(
                RepairKind::NumberFormat,
                Severity::Warning,
                &message,
                start,
                self.pos - start,
            )?;
            Scalar::Null
        };
        Ok(self.token(TokenKind::Number, start, Some(scalar), None, false))
    }

    fn read_word(&mut self) -> Result<Token, CoreError> {
        let start = self.pos;
        while self
            .input
            .get(self.pos)
            .is_some_and(|&c| is_word_start(c) || is_digit(c))
        {
            self.pos += 1;
        }
        let units = &self.input[start..self.pos];
        let keywords = [
            ("true", Scalar::Boolean(true), None, "true"),
            ("false", Scalar::Boolean(false), None, "false"),
            ("null", Scalar::Null, None, "null"),
            (
                "True",
                Scalar::Boolean(true),
                Some(RepairKind::PythonLiteral),
                "true",
            ),
            (
                "False",
                Scalar::Boolean(false),
                Some(RepairKind::PythonLiteral),
                "false",
            ),
            (
                "None",
                Scalar::Null,
                Some(RepairKind::PythonLiteral),
                "null",
            ),
            (
                "undefined",
                Scalar::Null,
                Some(RepairKind::PythonLiteral),
                "null",
            ),
            ("NaN", Scalar::Null, Some(RepairKind::NumberFormat), "null"),
            (
                "Infinity",
                Scalar::Null,
                Some(RepairKind::NumberFormat),
                "null",
            ),
        ];
        for (word, scalar, repair, spelling) in keywords {
            if units.iter().copied().eq(word.encode_utf16()) {
                if let Some(kind) = repair {
                    let message =
                        message(&["\"", word, "\" is not JSON; read it as ", spelling, "."])?;
                    self.report(kind, Severity::Info, &message, start, units.len())?;
                }
                return Ok(self.token(
                    TokenKind::Literal,
                    start,
                    Some(scalar),
                    Some(copy_units(units)?),
                    false,
                ));
            }
        }
        Ok(self.token(
            TokenKind::Literal,
            start,
            Some(Scalar::String(copy_units(units)?)),
            Some(copy_units(units)?),
            true,
        ))
    }
}

fn is_digit(code: u16) -> bool {
    (48..=57).contains(&code)
}
fn is_number_body(code: u16) -> bool {
    is_digit(code) || matches!(code, 46 | 45 | 43 | 101 | 69)
}
fn is_word_start(code: u16) -> bool {
    (97..=122).contains(&code) || (65..=90).contains(&code) || matches!(code, 95 | 36) || code > 127
}
fn hex_digit(code: u16) -> Option<u16> {
    match code {
        48..=57 => Some(code - 48),
        65..=70 => Some(code - 65 + 10),
        97..=102 => Some(code - 97 + 10),
        _ => None,
    }
}
fn check_limit(resource: Resource, limit: usize, requested: usize) -> Result<(), CoreError> {
    check_count(resource, limit, Some(requested))
}
fn check_count(
    resource: Resource,
    limit: usize,
    requested: Option<usize>,
) -> Result<(), CoreError> {
    if requested.is_none_or(|n| n > limit) {
        Err(CoreError::Limit(ResourceLimit {
            resource,
            limit,
            requested,
        }))
    } else {
        Ok(())
    }
}
fn push<T>(out: &mut Vec<T>, value: T) -> Result<(), CoreError> {
    out.try_reserve(1).map_err(|_| CoreError::Allocation)?;
    out.push(value);
    Ok(())
}
fn copy_units(units: &[u16]) -> Result<JsString, CoreError> {
    let mut out = Vec::new();
    out.try_reserve_exact(units.len())
        .map_err(|_| CoreError::Allocation)?;
    out.extend_from_slice(units);
    Ok(JsString::from_units(out))
}
fn encode(text: &str) -> Result<Vec<u16>, CoreError> {
    message(&[text])
}
fn message(parts: &[&str]) -> Result<Vec<u16>, CoreError> {
    let length = parts
        .iter()
        .try_fold(0usize, |n, s| n.checked_add(s.encode_utf16().count()))
        .ok_or(CoreError::Allocation)?;
    let mut out = Vec::new();
    out.try_reserve_exact(length)
        .map_err(|_| CoreError::Allocation)?;
    for part in parts {
        out.extend(part.encode_utf16());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(text: &str) -> Tokenization {
        tokenize_utf16(&text.encode_utf16().collect::<Vec<_>>(), &Limits::default()).unwrap()
    }
    fn string(token: &Token) -> &[u16] {
        match &token.value {
            Some(Scalar::String(s)) => s.units(),
            value => panic!("expected string, got {value:?}"),
        }
    }
    fn number(token: &Token) -> f64 {
        match token.value {
            Some(Scalar::Number(n)) => n,
            ref value => panic!("expected number, got {value:?}"),
        }
    }
    fn assert_repair(
        repair: &Repair,
        kind: RepairKind,
        severity: Severity,
        message: &str,
        offset: usize,
        length: usize,
        position: (usize, usize),
    ) {
        assert_eq!(repair.kind, kind);
        assert_eq!(repair.severity, severity);
        assert_eq!(repair.message, JsString::from(message));
        assert_eq!((repair.offset, repair.length), (offset, length));
        assert_eq!((repair.position.line, repair.position.column), position);
        assert_eq!(repair.space, CoordinateSpace::Original);
    }

    #[test]
    fn punctuation_and_offsets_include_eof() {
        let output = scan(" {\"a\":[1]},: ");
        assert_eq!(
            output.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
            [
                TokenKind::Lbrace,
                TokenKind::String,
                TokenKind::Colon,
                TokenKind::Lbracket,
                TokenKind::Number,
                TokenKind::Rbracket,
                TokenKind::Rbrace,
                TokenKind::Comma,
                TokenKind::Colon,
                TokenKind::Eof,
            ]
        );
        assert_eq!(
            output.tokens[1].span,
            Span {
                start: 2,
                end: 5,
                space: CoordinateSpace::Original
            }
        );
        assert_eq!(
            (output.tokens[9].span.start, output.tokens[9].span.end),
            (13, 13)
        );
        assert!(output.repairs.is_empty());
        assert_eq!(output.line_starts, [0]);
    }

    #[test]
    fn quoted_contents_and_all_escape_forms() {
        let output =
            scan(r#""True None null {} [] , : // /*" "a\nb\t\"c\\d\u0041\r\b\f\/\'\q" 'say "hi"'"#);
        assert_eq!(
            string(&output.tokens[0]),
            JsString::from("True None null {} [] , : // /*").units()
        );
        assert_eq!(
            string(&output.tokens[1]),
            JsString::from("a\nb\t\"c\\dA\r\u{8}\u{c}/'q").units()
        );
        assert_eq!(
            string(&output.tokens[2]),
            JsString::from("say \"hi\"").units()
        );
        assert_eq!(output.repairs.len(), 1);
        let opener = output.tokens[2].span.start;
        assert_repair(
            &output.repairs[0],
            RepairKind::SingleQuotes,
            Severity::Info,
            "Single-quoted string rewritten with double quotes.",
            opener,
            1,
            (1, opener + 1),
        );
    }

    #[test]
    fn raw_and_escaped_surrogates_are_code_units() {
        let input = [34, 0xd800, 0xd83d, 0xde00, 92, 117, 100, 99, 48, 48, 34];
        let output = tokenize_utf16(&input, &Limits::default()).unwrap();
        assert_eq!(string(&output.tokens[0]), [0xd800, 0xd83d, 0xde00, 0xdc00]);
        assert_eq!(output.tokens[0].span.end, input.len());
        assert!(output.repairs.is_empty());
    }

    #[test]
    fn malformed_unicode_preserves_remaining_text_and_emission_order() {
        let output = scan("'\\u12x\\u");
        assert_eq!(string(&output.tokens[0]), JsString::from("u12xu").units());
        assert_eq!(output.repairs.len(), 4);
        assert_repair(
            &output.repairs[1],
            RepairKind::UnexpectedToken,
            Severity::Warning,
            "Incomplete \\u escape; kept the characters as written.",
            1,
            2,
            (1, 2),
        );
        assert_repair(
            &output.repairs[2],
            RepairKind::UnexpectedToken,
            Severity::Warning,
            "Incomplete \\u escape; kept the characters as written.",
            6,
            2,
            (1, 7),
        );
        assert_repair(
            &output.repairs[3],
            RepairKind::UnterminatedString,
            Severity::Warning,
            "String was not closed before the end of the document; closed it there.",
            0,
            8,
            (1, 1),
        );
    }

    #[test]
    fn string_newline_recovery_and_cr_controls() {
        let output = scan("\"oops\n\"next\" \"\r\t\u{0}\"");
        assert_eq!(string(&output.tokens[0]), JsString::from("oops").units());
        assert_eq!(output.tokens[0].span.end, 5);
        assert_eq!(string(&output.tokens[1]), JsString::from("next").units());
        assert_eq!(string(&output.tokens[2]), [13, 9, 0]);
        assert_eq!(output.line_starts, [0, 6]);
        assert_repair(
            &output.repairs[0],
            RepairKind::UnterminatedString,
            Severity::Warning,
            "String was not closed before the end of the line; closed it there.",
            0,
            5,
            (1, 1),
        );
    }

    #[test]
    fn escaped_lf_updates_lines_but_does_not_close_string() {
        let output = scan("\"a\\\nb\\\rc\" '\\");
        assert_eq!(string(&output.tokens[0]), JsString::from("ab\rc").units());
        assert_eq!(output.line_starts, [0, 4]);
        assert_eq!(string(&output.tokens[1]), []);
        assert_repair(
            &output.repairs[1],
            RepairKind::UnterminatedString,
            Severity::Warning,
            "String was not closed before the end of the document; closed it there.",
            10,
            2,
            (2, 7),
        );
    }

    #[test]
    fn comments_have_exact_ranges_messages_and_line_positions() {
        let output = scan("\r// one\r\n/* two\n */\r/* unfinished\n");
        assert_eq!(output.tokens.len(), 1);
        assert_eq!(output.line_starts, [0, 9, 16, 34]);
        assert_repair(
            &output.repairs[0],
            RepairKind::Comment,
            Severity::Info,
            "Comment removed; JSON has no comments.",
            1,
            7,
            (1, 2),
        );
        assert_repair(
            &output.repairs[1],
            RepairKind::Comment,
            Severity::Info,
            "Comment removed; JSON has no comments.",
            9,
            10,
            (2, 1),
        );
        assert_repair(
            &output.repairs[2],
            RepairKind::Comment,
            Severity::Info,
            "Unterminated comment removed.",
            20,
            14,
            (3, 5),
        );
    }

    #[test]
    fn valid_number_forms_round_and_preserve_signed_zero() {
        let output = scan("1 -2 3.5 1e3 -1.5E-2 01 1.0 1.e2 9007199254740993 -0 -1e-9999");
        let actual: Vec<_> = output.tokens[..11].iter().map(number).collect();
        assert_eq!(
            actual[..9],
            [1., -2., 3.5, 1000., -0.015, 1., 1., 100., 9007199254740992.]
        );
        assert_eq!(actual[9].to_bits(), (-0.0f64).to_bits());
        assert_eq!(actual[10].to_bits(), (-0.0f64).to_bits());
        assert!(output.repairs.is_empty());
    }

    #[test]
    fn repaired_numbers_use_javascript_spelling() {
        let output = scan("+1 .5 -.5 5. +1e21 +1e-7 +1e-6 +0 -0.");
        let messages: Vec<_> = output
            .repairs
            .iter()
            .map(|r| r.message.to_utf8().unwrap())
            .collect();
        assert_eq!(
            messages,
            [
                "Number \"+1\" rewritten as 1.",
                "Number \".5\" rewritten as 0.5.",
                "Number \"-.5\" rewritten as -0.5.",
                "Number \"5.\" rewritten as 5.",
                "Number \"+1e21\" rewritten as 1e+21.",
                "Number \"+1e-7\" rewritten as 1e-7.",
                "Number \"+1e-6\" rewritten as 0.000001.",
                "Number \"+0\" rewritten as 0.",
                "Number \"-0.\" rewritten as 0.",
            ]
        );
        assert!(output
            .repairs
            .iter()
            .all(|r| r.kind == RepairKind::NumberFormat && r.severity == Severity::Info));
    }

    #[test]
    fn greedy_invalid_numbers_and_nonfinite_replace_with_null() {
        for text in [
            "1.2.3", "1-2", "+", "-", ".", "1e", "1e+", "1e400", "--1", "+.e2",
        ] {
            let output = scan(text);
            assert_eq!(output.tokens.len(), 2, "{text}");
            assert_eq!(output.tokens[0].value, Some(Scalar::Null));
            assert_eq!(output.tokens[0].kind, TokenKind::Number);
            assert_repair(
                &output.repairs[0],
                RepairKind::NumberFormat,
                Severity::Warning,
                &format!("\"{text}\" is not a valid number; replaced it with null."),
                0,
                text.len(),
                (1, 1),
            );
        }
        let output = scan("0x10 -Infinity");
        assert_eq!(number(&output.tokens[0]), 0.);
        assert_eq!(string(&output.tokens[1]), JsString::from("x10").units());
        assert_eq!(output.tokens[2].value, Some(Scalar::Null));
        assert_eq!(output.tokens[3].value, Some(Scalar::Null));
        assert_eq!(output.repairs.len(), 2);
    }

    #[test]
    fn keywords_keep_raw_spelling_and_exact_repairs() {
        let output = scan("true false null True False None undefined NaN Infinity name $a _2");
        let expected = [
            Scalar::Boolean(true),
            Scalar::Boolean(false),
            Scalar::Null,
            Scalar::Boolean(true),
            Scalar::Boolean(false),
            Scalar::Null,
            Scalar::Null,
            Scalar::Null,
            Scalar::Null,
        ];
        for (token, scalar) in output.tokens.iter().zip(expected) {
            assert_eq!(token.value, Some(scalar));
            assert!(!token.bare);
            assert!(token.text.is_some());
        }
        assert_eq!(output.repairs.len(), 6);
        let offset = output.tokens[3].span.start;
        assert_repair(
            &output.repairs[0],
            RepairKind::PythonLiteral,
            Severity::Info,
            "\"True\" is not JSON; read it as true.",
            offset,
            4,
            (1, offset + 1),
        );
        assert_eq!(
            output.repairs[4].message,
            JsString::from("\"NaN\" is not JSON; read it as null.")
        );
        assert_eq!(output.repairs[5].kind, RepairKind::NumberFormat);
        for token in &output.tokens[9..12] {
            assert!(token.bare);
            assert_eq!(
                Some(string(token)),
                token.text.as_ref().map(JsString::units)
            );
        }
    }

    #[test]
    fn nonascii_whitespace_surrogates_and_unknown_units() {
        let input = [0xfeff, 0xa0, 0xd800, 48, 32, 127, 47, 33, 12];
        let output = tokenize_utf16(&input, &Limits::default()).unwrap();
        assert_eq!(string(&output.tokens[0]), &input[..4]);
        assert!(output.tokens[0].bare);
        assert_eq!(output.tokens.len(), 6);
        for (token, unit) in output.tokens[1..5].iter().zip([127, 47, 33, 12]) {
            assert_eq!(token.kind, TokenKind::Literal);
            assert_eq!(token.value, Some(Scalar::Null));
            assert_eq!(token.text.as_ref().unwrap().units(), [unit]);
            assert!(!token.bare);
        }
        assert!(output.repairs.is_empty());
    }

    #[test]
    fn incremental_scanner_only_records_scanned_prefix() {
        let units: Vec<_> = "1 \n/*not read*/\n2".encode_utf16().collect();
        let limits = Limits::default();
        let mut scanner = Scanner::new(&units, &limits).unwrap();
        assert_eq!(number(&scanner.next_token().unwrap()), 1.);
        assert_eq!(scanner.position_at(0), Position { line: 1, column: 1 });
        let (repairs, lines) = scanner.into_parts();
        assert!(repairs.is_empty());
        assert_eq!(lines, [0]);
    }

    #[test]
    fn input_token_and_repair_boundaries_return_typed_errors() {
        let input: Vec<_> = "'a'".encode_utf16().collect();
        let limits = Limits {
            max_input_units: 2,
            ..Limits::default()
        };
        assert_eq!(
            tokenize_utf16(&input, &limits),
            Err(CoreError::Limit(ResourceLimit {
                resource: Resource::Input,
                limit: 2,
                requested: Some(3),
            }))
        );
        let limits = Limits {
            max_tokens: 1,
            ..Limits::default()
        };
        assert_eq!(
            tokenize_utf16(&input, &limits),
            Err(CoreError::Limit(ResourceLimit {
                resource: Resource::Tokens,
                limit: 1,
                requested: Some(2),
            }))
        );
        assert!(tokenize_utf16(&[], &limits).is_ok());
        let limits = Limits {
            max_tokens: 0,
            ..Limits::default()
        };
        assert_eq!(
            tokenize_utf16(&[], &limits),
            Err(CoreError::Limit(ResourceLimit {
                resource: Resource::Tokens,
                limit: 0,
                requested: Some(1),
            }))
        );
        let limits = Limits {
            max_repairs: 0,
            ..Limits::default()
        };
        assert_eq!(
            tokenize_utf16(&input, &limits),
            Err(CoreError::Limit(ResourceLimit {
                resource: Resource::Repairs,
                limit: 0,
                requested: Some(1),
            }))
        );
        let limits = Limits {
            max_input_units: 3,
            max_tokens: 2,
            max_repairs: 1,
            ..Limits::default()
        };
        assert!(tokenize_utf16(&input, &limits).is_ok());
    }

    #[test]
    fn bounded_generated_code_units_make_progress_and_keep_source_ranges() {
        // Deterministic generated cases exercise arbitrary UTF-16, not UTF-8.
        let alphabet = [
            0, 9, 10, 13, 32, 34, 39, 43, 45, 46, 47, 42, 48, 49, 58, 65, 69, 92, 97, 101, 117,
            123, 125, 127, 128, 0xfeff, 0xd800, 0xdc00,
        ];
        let mut state = 0x4fa38f00u32;
        for len in 0..128 {
            let input: Vec<_> = (0..len)
                .map(|_| {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    alphabet[state as usize % alphabet.len()]
                })
                .collect();
            let output = tokenize_utf16(&input, &Limits::default()).unwrap();
            let mut end = 0;
            for token in &output.tokens {
                assert!(token.span.start >= end);
                assert!(token.span.end <= input.len());
                assert_eq!(token.span.space, CoordinateSpace::Original);
                if token.kind != TokenKind::Eof {
                    assert!(token.span.start < token.span.end);
                }
                end = token.span.end;
            }
            assert_eq!(output.tokens.last().unwrap().kind, TokenKind::Eof);
            assert_eq!(end, input.len());
            assert_eq!(output.line_starts[0], 0);
            assert!(output.line_starts.windows(2).all(|pair| pair[0] < pair[1]));
            for &start in &output.line_starts[1..] {
                assert_eq!(input[start - 1], 10);
            }
            for repair in output.repairs {
                let line = output
                    .line_starts
                    .partition_point(|&start| start <= repair.offset);
                assert_eq!(repair.position.line, line);
                assert_eq!(
                    repair.position.column,
                    repair.offset - output.line_starts[line - 1] + 1
                );
            }
        }
    }
}
