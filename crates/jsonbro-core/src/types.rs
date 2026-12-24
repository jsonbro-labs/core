use crate::{JsString, LongNumber};
use serde::{Deserialize, Serialize};

/// The text addressed by a source span.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoordinateSpace {
    /// Original caller-supplied UTF-16 input.
    Original,
    /// Escaped-document decoding produced different coordinate text.
    Prepared,
}
/// A half-open UTF-16 code-unit source interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    /// First included code unit.
    pub start: usize,
    /// First excluded code unit.
    pub end: usize,
    /// Coordinate text being addressed.
    pub space: CoordinateSpace,
}
/// One-based source line and UTF-16 column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    /// One-based line number.
    pub line: usize,
    /// One-based code-unit column.
    pub column: usize,
}
/// Configurable safety bounds, distinct from upstream algorithm settings.
///
/// The defaults accept ordinary documents of the largest input size. Text with very many
/// short values reaches the node limit sooner: `[7,7,…]` does at 20 million units. On 64-bit
/// targets the nodes take about 0.5 GB there, with names, strings and the text on top.
/// Lower the limits where that is too much. One document's text never exceeds
/// `u32::MAX - 1` units, even when the options allow more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Maximum input UTF-16 units.
    pub max_input_units: usize,
    /// Maximum arena nodes.
    pub max_nodes: usize,
    /// Maximum open-container depth.
    pub max_depth: usize,
    /// Maximum scanner tokens.
    pub max_tokens: usize,
    /// Maximum repair diagnostics.
    pub max_repairs: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_units: 64 * 1024 * 1024,
            max_nodes: 10_000_000,
            max_depth: 65_535,
            max_tokens: 40_000_000,
            max_repairs: 2_000_000,
        }
    }
}
/// Options shared by single-document parser entry points.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseOptions {
    /// Resource limits; never inferred from frontend settings.
    pub limits: Limits,
}
/// Byte-input decoding policy, selected explicitly by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Utf8Policy {
    /// Reject malformed byte sequences with a typed error.
    Strict,
    /// Replace malformed byte sequences with U+FFFD.
    Replace,
}
/// Decoded JSON scalar value. Numbers are binary64, as in JavaScript, wherever that keeps
/// their value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Scalar {
    /// JSON null.
    Null,
    /// JSON boolean.
    Boolean(bool),
    /// IEEE754 binary64, including signed zero.
    Number(f64),
    /// A number that would have another value if it were printed as binary64.
    LongNumber(LongNumber),
    /// UTF-16 string, including isolated surrogates.
    String(JsString),
}
/// The syntactic kind of an arena node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NodeKind {
    /// An ordered object occurrence list, including duplicate keys.
    Object,
    /// An ordered array.
    Array,
    /// A decoded scalar.
    Scalar(Scalar),
}
/// Scanner token category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenKind {
    /// Opening object brace.
    Lbrace,
    /// Closing object brace.
    Rbrace,
    /// Opening array bracket.
    Lbracket,
    /// Closing array bracket.
    Rbracket,
    /// Property separator.
    Colon,
    /// Item separator.
    Comma,
    /// Quoted string.
    String,
    /// Numeric spelling.
    Number,
    /// Word or unknown code unit.
    Literal,
    /// End of input.
    Eof,
}
/// One scanner token and its original lexical evidence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Token {
    /// Token category.
    pub kind: TokenKind,
    /// UTF-16 source interval.
    pub span: Span,
    /// Decoded value when the scanner supplies one.
    pub value: Option<Scalar>,
    /// Raw bare-word spelling when supplied.
    pub text: Option<JsString>,
    /// Whether a bare word may require quoting.
    pub bare: bool,
}
/// Diagnostic severity as reported by upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// An informational spelling repair.
    Info,
    /// A warning, which need not be structural.
    Warning,
    /// An error recovered into a result.
    Error,
}
/// Stable upstream repair categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RepairKind {
    /// Single-quoted string.
    SingleQuotes,
    /// Unquoted name/value.
    UnquotedKey,
    /// Python/undefined literal spelling.
    PythonLiteral,
    /// Declared upstream category; not emitted at the pinned revision.
    TrailingComma,
    /// Comment removed.
    Comment,
    /// Number normalized or replaced.
    NumberFormat,
    /// Duplicate object key.
    DuplicateKey,
    /// Whole escaped document decoded.
    EscapedQuotes,
    /// Missing item comma.
    MissingComma,
    /// Missing property colon.
    MissingColon,
    /// Missing value synthesized.
    MissingValue,
    /// String closed at newline/EOF.
    UnterminatedString,
    /// Container closed at EOF.
    UnclosedContainer,
    /// Wrong closing bracket.
    MismatchedBracket,
    /// Unexpected token ignored or reinterpreted.
    UnexpectedToken,
    /// Content after root ignored.
    TrailingContent,
    /// Empty input replaced by null.
    EmptyDocument,
}
impl RepairKind {
    /// Whether this kind changes structure, independently of severity.
    pub fn is_structural(self) -> bool {
        matches!(
            self,
            Self::MissingComma
                | Self::MissingColon
                | Self::MissingValue
                | Self::UnterminatedString
                | Self::UnclosedContainer
                | Self::MismatchedBracket
                | Self::UnexpectedToken
                | Self::TrailingContent
                | Self::EmptyDocument
        )
    }
}
/// A recoverable diagnostic with exact upstream coordinates and message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repair {
    /// Stable category.
    pub kind: RepairKind,
    /// Reported severity.
    pub severity: Severity,
    /// Exact UTF-16 message.
    pub message: JsString,
    /// Source start offset, possibly at EOF.
    pub offset: usize,
    /// Reported length; synthetic EOF diagnostics may extend past input.
    pub length: usize,
    /// One-based line and column.
    pub position: Position,
    /// Coordinate text being addressed.
    pub space: CoordinateSpace,
}
/// Pretty-printing options; compact output is a separate operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatOptions {
    /// Spaces per depth; zero still retains pretty line breaks.
    pub indent: usize,
    /// Maximum UTF-16 output units.
    pub max_output_units: usize,
}
impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            indent: 2,
            max_output_units: 128 * 1024 * 1024,
        }
    }
}
/// Options for structural comparison, independent of parsing strictness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffOptions {
    /// Suppress right-only object keys and array additions.
    pub strict: bool,
    /// Most work to spend matching two arrays by content: the product of their
    /// lengths, without equal elements at either end. Arrays past it are compared by
    /// position, and zero does so for all. Records matched by identity never need it.
    /// Applies to each array, so it does not bound the whole comparison.
    pub array_align_budget: usize,
    /// Most path segments in all operations together, at 16 bytes each on 64-bit
    /// targets. Many changes deep inside a document need memory far beyond its size;
    /// the reference has no such limit.
    pub max_path_segments: usize,
}
impl Default for DiffOptions {
    fn default() -> Self {
        Self {
            strict: false,
            array_align_budget: 1_000_000,
            max_path_segments: 16_000_000,
        }
    }
}
/// Which part of a formatted document to search.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchScope {
    /// Everything, including indents and punctuation.
    #[default]
    All,
    /// Matches inside one property name, whose quotes belong to it.
    Keys,
    /// Matches inside one scalar value, whose quotes belong to it.
    Values,
}
/// Options for searching a formatted document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchOptions {
    /// Tell uppercase from lowercase.
    pub match_case: bool,
    /// Take the term for a regular expression.
    pub regex: bool,
    /// Where matches count.
    pub scope: SearchScope,
    /// Stop after this many matches.
    pub max_matches: usize,
    /// Most matching steps of a regular expression in the whole search. A step is one
    /// instruction of the pattern, or one unit where an instruction looks at several.
    /// Some patterns need a number of steps that doubles with each unit of a line. They
    /// fail with [`CoreError::Limit`](crate::CoreError::Limit) here, and freeze the
    /// reference. The default takes from one to about ten seconds.
    ///
    /// A pattern such as `(a|b)*` must remember every choice in a line. One that needs
    /// more than 8,388,608 of them fails with the same error whatever this value is.
    /// This one does on a line of 1.9 million units. Groups inside groups add to it.
    pub max_work: usize,
}
impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            match_case: false,
            regex: false,
            scope: SearchScope::All,
            max_matches: 50_000,
            max_work: 1_000_000_000,
        }
    }
}
