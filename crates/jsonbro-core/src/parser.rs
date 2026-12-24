//! A recovering parser that always produces a document.
//!
//! Recovery happens inside one iterative pass, so combined faults are repaired
//! together and each repair is reported. The state machine, messages and report
//! order follow the pinned reference exactly.

use crate::bounds::{check_limit, message, push};
use crate::nodes::{Interner, NameId, Nodes, Place, MAX_UNITS};
use crate::strict::is_strict_json;
use crate::text::hex_digit;
use crate::tokenizer::Scanner;
use crate::{
    format_number, CoordinateSpace, CoreError, Document, JsString, Limits, NodeId, NodeKind,
    ParseOptions, Position, Repair, RepairKind, Resource, Scalar, Severity, Span, Token, TokenKind,
    Utf8Policy,
};
use std::borrow::Cow;

/// Largest input probed for backslash-escaped quotes, as in the reference.
const ESCAPED_JSON_LIMIT: usize = 16 * 1024 * 1024;

/// Parse text, repairing what can be repaired.
///
/// Malformed input is not an error: the result carries [`Document::repairs`].
/// Errors report exceeded [`Limits`] or a failed allocation only.
///
/// ```
/// use jsonbro_core::{minify, parse, ParseOptions, RepairKind};
///
/// let document = parse("{'on': True // yes", &ParseOptions::default())?;
/// assert_eq!(minify(&document, 100)?.to_utf8()?, r#"{"on":true}"#);
///
/// // In the order of the text. What was never closed is reported where it opens.
/// let kinds: Vec<_> = document.repairs().iter().map(|repair| repair.kind).collect();
/// assert_eq!(
///     kinds,
///     [
///         RepairKind::UnclosedContainer,
///         RepairKind::SingleQuotes,
///         RepairKind::PythonLiteral,
///         RepairKind::Comment,
///     ]
/// );
/// let name = &document.repairs()[1];
/// assert_eq!((name.position.line, name.position.column, name.length), (1, 2, 1));
/// # Ok::<(), jsonbro_core::CoreError>(())
/// ```
pub fn parse(input: &str, options: &ParseOptions) -> Result<Document, CoreError> {
    let units = encode_input(input, &options.limits)?;
    parse_string(JsString::from_units(units), options)
}

/// Parse UTF-16 input, preserving isolated surrogates.
pub fn parse_utf16(input: &[u16], options: &ParseOptions) -> Result<Document, CoreError> {
    check_limit(Resource::Input, options.limits.max_input_units, input.len())?;
    parse_string(crate::bounds::copy_units(input)?, options)
}

/// Parse a string the caller no longer needs, without copying it.
///
/// It becomes [`Document::source`]. The other entry points hold a copy of their input
/// while they parse.
pub fn parse_string(input: JsString, options: &ParseOptions) -> Result<Document, CoreError> {
    parse_in(&mut Workspace::default(), input, options)
}

/// Decode UTF-8 bytes under an explicit policy, then parse.
///
/// One leading byte order mark is removed, as the reference file reader does.
/// [`Document::source`] holds the decoded text without it.
pub fn parse_bytes(
    input: &[u8],
    policy: Utf8Policy,
    options: &ParseOptions,
) -> Result<Document, CoreError> {
    parse(&decode(input, policy)?, options)
}

/// Encode text as UTF-16, checking the input limit before allocating.
pub(crate) fn encode_input(input: &str, limits: &Limits) -> Result<Vec<u16>, CoreError> {
    let units = input.encode_utf16().count();
    check_limit(Resource::Input, limits.max_input_units, units)?;
    message(&[input])
}

/// Decode UTF-8 without its leading byte order mark.
pub(crate) fn decode(input: &[u8], policy: Utf8Policy) -> Result<Cow<'_, str>, CoreError> {
    let bom = usize::from(input.starts_with(b"\xef\xbb\xbf")) * 3;
    let body = &input[bom..];
    match (std::str::from_utf8(body), policy) {
        (Ok(text), _) => Ok(Cow::Borrowed(text)),
        (Err(error), Utf8Policy::Strict) => Err(CoreError::InvalidUtf8 {
            offset: bom + error.valid_up_to(),
        }),
        (Err(_), Utf8Policy::Replace) => Ok(String::from_utf8_lossy(body)),
    }
}

/// The parser's working memory, which a series of small documents can share.
#[derive(Default)]
pub(crate) struct Workspace {
    stack: Vec<Frame>,
}

pub(crate) fn parse_in(
    workspace: &mut Workspace,
    source: JsString,
    options: &ParseOptions,
) -> Result<Document, CoreError> {
    let limits = &options.limits;
    let longest = limits.max_input_units.min(MAX_UNITS);
    check_limit(Resource::Input, longest, source.len())?;
    let prepared = unescape_document(source.units())?;
    let (text, space) = match &prepared {
        Some(text) => (text, CoordinateSpace::Prepared),
        None => (&source, CoordinateSpace::Original),
    };
    let mut parser = Parser {
        scanner: Scanner::new(text.units(), limits, space)?,
        limits,
        lookahead: None,
        stack: std::mem::take(&mut workspace.stack),
        nodes: Nodes::default(),
        interner: Interner::default(),
        roots: Vec::new(),
        state: State::Value,
    };
    parser.run()?;
    let Parser {
        scanner,
        nodes,
        interner,
        roots,
        stack,
        ..
    } = parser;
    workspace.stack = stack;
    let (mut repairs, line_starts) = scanner.into_parts();
    // Stable, so repairs at one offset keep the order they were reported in.
    repairs.sort_by_key(|repair| repair.offset);
    if prepared.is_some() {
        check_limit(Resource::Repairs, limits.max_repairs, repairs.len() + 1)?;
        let note = "The document was JSON with backslash-escaped quotes; read the unescaped form.";
        repairs.insert(
            0,
            Repair {
                kind: RepairKind::EscapedQuotes,
                severity: Severity::Info,
                message: JsString::from(note),
                offset: 0,
                length: 0,
                position: Position { line: 1, column: 1 },
                space,
            },
        );
    }
    Ok(Document {
        source,
        prepared,
        nodes,
        names: interner.names,
        roots,
        repairs,
        line_starts,
    })
}

/// Decode a document that was serialised into a string without its quotes.
///
/// Applies only when the input is not JSON as written and its decoded form is.
fn unescape_document(raw: &[u16]) -> Result<Option<JsString>, CoreError> {
    if raw.len() > ESCAPED_JSON_LIMIT
        || !raw.windows(2).any(|pair| pair == [92, 34])
        || is_strict_json(raw)?
    {
        return Ok(None);
    }
    let mut out = Vec::new();
    out.try_reserve_exact(raw.len())
        .map_err(|_| CoreError::Allocation)?;
    let mut i = 0;
    while let Some(&unit) = raw.get(i) {
        i += 1;
        if unit != 92 {
            out.push(unit);
            continue;
        }
        let Some(&escaped) = raw.get(i) else {
            out.push(92);
            break;
        };
        i += 1;
        out.push(match escaped {
            98 => 8,
            102 => 12,
            110 => 10,
            114 => 13,
            116 => 9,
            117 => {
                let hex = raw.get(i..i + 4).unwrap_or_default();
                let value = hex
                    .iter()
                    .try_fold(0, |value, &c| hex_digit(c).map(|digit| value * 16 + digit));
                match value {
                    Some(value) if !hex.is_empty() => {
                        i += 4;
                        value
                    }
                    _ => 117,
                }
            }
            other => other,
        });
    }
    Ok(is_strict_json(&out)?.then(|| JsString::from_units(out)))
}

/// What the parser is looking for next.
#[derive(Clone, Copy)]
enum State {
    Value,
    Key,
    Separator,
}

struct Frame {
    node: NodeId,
    object: bool,
    /// The property name awaiting a value.
    key: Option<NameId>,
    start: usize,
    last_child: Option<NodeId>,
    /// Where the interner was when this opened.
    entered: usize,
}

struct Parser<'a> {
    scanner: Scanner<'a>,
    limits: &'a Limits,
    /// One token of lookahead, so a decision can decline to consume it.
    lookahead: Option<Token>,
    stack: Vec<Frame>,
    nodes: Nodes,
    interner: Interner,
    roots: Vec<NodeId>,
    state: State,
}

impl Parser<'_> {
    fn take(&mut self) -> Result<Token, CoreError> {
        match self.lookahead.take() {
            Some(token) => Ok(token),
            None => self.scanner.next_token(),
        }
    }

    fn report(
        &mut self,
        kind: RepairKind,
        severity: Severity,
        text: &str,
        offset: usize,
        length: usize,
    ) -> Result<(), CoreError> {
        self.scanner
            .report_text(kind, severity, text, offset, length)
    }

    /// Report a message that quotes a name, which may not be valid Unicode.
    fn report_name(
        &mut self,
        (kind, severity): (RepairKind, Severity),
        (before, name, after): (&str, &JsString, &str),
        offset: usize,
        length: usize,
    ) -> Result<(), CoreError> {
        let mut text = message(&[before])?;
        text.try_reserve(name.len() + after.len())
            .map_err(|_| CoreError::Allocation)?;
        text.extend_from_slice(name.units());
        text.extend(after.encode_utf16());
        self.scanner.report(kind, severity, text, offset, length)
    }

    fn run(&mut self) -> Result<(), CoreError> {
        let first = self.take()?;
        if first.kind == TokenKind::Eof {
            self.report(
                RepairKind::EmptyDocument,
                Severity::Error,
                "The document is empty; read it as null.",
                first.span.start,
                1,
            )?;
            self.add_node(NodeKind::Scalar(Scalar::Null), None)?;
            return Ok(());
        }
        self.lookahead = Some(first);
        loop {
            let token = self.take()?;
            if token.kind == TokenKind::Eof {
                return self.close_at_eof(token.span);
            }
            match self.state {
                State::Value => self.on_value(token)?,
                State::Key => self.on_key(token)?,
                State::Separator => {
                    if self.on_separator(token)? {
                        return Ok(());
                    }
                }
            }
        }
    }

    fn on_value(&mut self, token: Token) -> Result<(), CoreError> {
        let Span { start, end, .. } = token.span;
        match token.kind {
            TokenKind::Lbrace => self.open(true, token.span),
            TokenKind::Lbracket => self.open(false, token.span),
            // Reached from an empty container, or after a trailing comma.
            TokenKind::Rbrace | TokenKind::Rbracket => self.close(token.kind, token.span),
            TokenKind::String | TokenKind::Number | TokenKind::Literal => {
                if let (true, Some(text)) = (token.bare, &token.text) {
                    self.report_name(
                        (RepairKind::UnquotedKey, Severity::Warning),
                        ("\"", text, "\" is not quoted; read it as a string."),
                        start,
                        end - start,
                    )?;
                }
                self.attach(token.value.unwrap_or(Scalar::Null), token.span)?;
                self.state = State::Separator;
                Ok(())
            }
            TokenKind::Colon | TokenKind::Comma | TokenKind::Eof => self.report(
                RepairKind::UnexpectedToken,
                Severity::Warning,
                &format!(
                    "Unexpected \"{}\" where a value was expected; skipped it.",
                    describe(token.kind)
                ),
                start,
                (end - start).max(1),
            ),
        }
    }

    fn on_key(&mut self, token: Token) -> Result<(), CoreError> {
        let Span { start, end, .. } = token.span;
        match token.kind {
            TokenKind::Rbrace | TokenKind::Rbracket => self.close(token.kind, token.span),
            TokenKind::String | TokenKind::Number | TokenKind::Literal => {
                if let (true, Some(text)) = (token.bare, &token.text) {
                    self.report_name(
                        (RepairKind::UnquotedKey, Severity::Info),
                        ("Property name \"", text, "\" was not quoted; quoted it."),
                        start,
                        end - start,
                    )?;
                } else if token.kind == TokenKind::Number {
                    self.report(
                        RepairKind::UnquotedKey,
                        Severity::Info,
                        "Numeric property name quoted.",
                        start,
                        end - start,
                    )?;
                }
                let key = self.interner.intern(Cow::Owned(property_name(token)))?;
                let repeated = match self.stack.last() {
                    Some(frame) => self.interner.is_repeated(key, frame.node)?,
                    None => false,
                };
                if repeated {
                    let name = self.interner.names[key].clone();
                    self.report_name(
                        (RepairKind::DuplicateKey, Severity::Warning),
                        ("Duplicate property \"", &name, "\"; the later value wins."),
                        start,
                        end - start,
                    )?;
                }
                if let Some(frame) = self.stack.last_mut() {
                    frame.key = Some(key);
                }
                self.expect_colon()?;
                self.state = State::Value;
                Ok(())
            }
            TokenKind::Comma => self.report(
                RepairKind::UnexpectedToken,
                Severity::Info,
                "Extra comma removed.",
                start,
                1,
            ),
            TokenKind::Lbrace | TokenKind::Lbracket | TokenKind::Colon | TokenKind::Eof => self
                .report(
                    RepairKind::UnexpectedToken,
                    Severity::Warning,
                    &format!(
                        "Unexpected \"{}\" where a property name was expected; skipped it.",
                        describe(token.kind)
                    ),
                    start,
                    (end - start).max(1),
                ),
        }
    }

    /// Handle the position between items. Returns true when parsing is complete.
    fn on_separator(&mut self, token: Token) -> Result<bool, CoreError> {
        let Span { start, end, .. } = token.span;
        match token.kind {
            TokenKind::Comma => {}
            TokenKind::Rbrace | TokenKind::Rbracket => {
                self.close(token.kind, token.span)?;
                return Ok(false);
            }
            _ if self.stack.is_empty() => {
                self.report(
                    RepairKind::TrailingContent,
                    Severity::Error,
                    "Ignored extra content after the end of the document.",
                    start,
                    (end - start).max(1),
                )?;
                return Ok(true);
            }
            _ => {
                self.report(
                    RepairKind::MissingComma,
                    Severity::Warning,
                    "Missing comma between items; inserted one.",
                    start,
                    1,
                )?;
                // The token starts the next item; let that state read it.
                self.lookahead = Some(token);
            }
        }
        self.state = match self.stack.last() {
            Some(frame) if frame.object => State::Key,
            _ => State::Value,
        };
        Ok(false)
    }

    fn expect_colon(&mut self) -> Result<(), CoreError> {
        let token = self.take()?;
        if token.kind != TokenKind::Colon {
            self.report(
                RepairKind::MissingColon,
                Severity::Warning,
                "Missing \":\" after a property name; inserted one.",
                token.span.start,
                1,
            )?;
            self.lookahead = Some(token);
        }
        Ok(())
    }

    fn open(&mut self, object: bool, span: Span) -> Result<(), CoreError> {
        check_limit(Resource::Depth, self.limits.max_depth, self.stack.len() + 1)?;
        let kind = if object {
            NodeKind::Object
        } else {
            NodeKind::Array
        };
        let node = self.add_node(kind, Some(span))?;
        push(
            &mut self.stack,
            Frame {
                node,
                object,
                key: None,
                start: span.start,
                last_child: None,
                entered: self.interner.enter(),
            },
        )?;
        self.state = if object { State::Key } else { State::Value };
        Ok(())
    }

    /// Close the innermost container, whichever closer was written.
    fn close(&mut self, closer: TokenKind, span: Span) -> Result<(), CoreError> {
        let Some(frame) = self.stack.last_mut() else {
            return self.report(
                RepairKind::UnexpectedToken,
                Severity::Warning,
                &format!("Unmatched \"{}\"; ignored it.", describe(closer)),
                span.start,
                1,
            );
        };
        let (object, node, pending) = (frame.object, frame.node, frame.key);
        if (closer == TokenKind::Rbrace) != object {
            self.report(
                RepairKind::MismatchedBracket,
                Severity::Warning,
                &format!(
                    "Closed with \"{}\" what was opened as {}.",
                    describe(closer),
                    if object { "an object" } else { "an array" }
                ),
                span.start,
                1,
            )?;
        }
        if let Some(key) = pending {
            let name = self.interner.names[key].clone();
            self.report_name(
                (RepairKind::MissingValue, Severity::Warning),
                ("Property \"", &name, "\" had no value; used null."),
                span.start,
                1,
            )?;
            self.add_node(NodeKind::Scalar(Scalar::Null), None)?;
        }
        self.nodes[node].close(span.end);
        if let Some(frame) = self.stack.pop() {
            self.interner.leave(frame.entered);
        }
        self.state = State::Separator;
        Ok(())
    }

    fn close_at_eof(&mut self, eof: Span) -> Result<(), CoreError> {
        while let Some(frame) = self.stack.last() {
            let (object, start) = (frame.object, frame.start);
            let line = self.scanner.position_at(start).line;
            self.report(
                RepairKind::UnclosedContainer,
                Severity::Warning,
                &format!(
                    "{} opened on line {line} was never closed; closed it at the end.",
                    if object { "Object" } else { "Array" }
                ),
                start,
                1,
            )?;
            let closer = if object {
                TokenKind::Rbrace
            } else {
                TokenKind::Rbracket
            };
            self.close(closer, eof)?;
        }
        if self.roots.is_empty() {
            self.report(
                RepairKind::MissingValue,
                Severity::Error,
                "The document held no value; read it as null.",
                eof.start,
                1,
            )?;
            self.add_node(NodeKind::Scalar(Scalar::Null), None)?;
        }
        Ok(())
    }

    /// Add a scalar, if it belongs anywhere.
    fn attach(&mut self, value: Scalar, span: Span) -> Result<(), CoreError> {
        match self.stack.last() {
            // A second root-level scalar; the first root stands.
            None if !self.roots.is_empty() => Ok(()),
            Some(frame) if frame.object && frame.key.is_none() => {
                let offset = self.scanner.offset();
                self.report(
                    RepairKind::UnexpectedToken,
                    Severity::Warning,
                    "Value without a property name; skipped it.",
                    offset,
                    1,
                )
            }
            _ => self
                .add_node(NodeKind::Scalar(value), Some(span))
                .map(|_| ()),
        }
    }

    /// Append a node to the innermost container, or as another root.
    fn add_node(&mut self, kind: NodeKind, span: Option<Span>) -> Result<NodeId, CoreError> {
        check_limit(Resource::Nodes, self.limits.max_nodes, self.nodes.len() + 1)?;
        let depth = self.stack.len();
        let place = self.stack.last_mut().map(|frame| Place {
            parent: frame.node,
            previous: frame.last_child,
            name: frame.key.take(),
            depth,
        });
        let span = span.map(|span| (span.start, span.end));
        let id = self.nodes.add(kind, place, span)?;
        match self.stack.last_mut() {
            Some(frame) => frame.last_child = Some(id),
            None => push(&mut self.roots, id)?,
        }
        Ok(id)
    }
}

/// JavaScript's `String(token.value ?? token.text ?? '')`.
fn property_name(token: Token) -> JsString {
    match token.value {
        Some(Scalar::String(name)) => name,
        Some(Scalar::Boolean(value)) => JsString::from(if value { "true" } else { "false" }),
        Some(Scalar::Number(value)) => JsString::from(format_number(value)),
        Some(Scalar::LongNumber(value)) => JsString::from(value.as_str()),
        Some(Scalar::Null) | None => token.text.unwrap_or_default(),
    }
}

fn describe(kind: TokenKind) -> &'static str {
    match kind {
        TokenKind::Lbrace => "{",
        TokenKind::Rbrace => "}",
        TokenKind::Lbracket => "[",
        TokenKind::Rbracket => "]",
        TokenKind::Colon => ":",
        TokenKind::Comma => ",",
        // Only punctuation is ever quoted back to the reader.
        TokenKind::String | TokenKind::Number | TokenKind::Literal | TokenKind::Eof => "",
    }
}
