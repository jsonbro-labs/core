use crate::{JsString, NodeId};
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
    /// Maximum formatted UTF-16 units.
    pub max_output_units: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_units: 64 * 1024 * 1024,
            max_nodes: 2_000_000,
            max_depth: 65_535,
            max_tokens: 8_000_000,
            max_repairs: 100_000,
            max_output_units: 128 * 1024 * 1024,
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
/// Decoded JSON scalar value, using JavaScript binary64 number semantics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Scalar {
    /// JSON null.
    Null,
    /// JSON boolean.
    Boolean(bool),
    /// IEEE754 binary64, including signed zero.
    Number(f64),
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
/// Ordered parser events used by formatting independently of value projection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ParseEvent {
    /// Begin an object occurrence.
    BeginObject(NodeId),
    /// End the innermost object.
    EndObject,
    /// Begin an array occurrence.
    BeginArray(NodeId),
    /// End the innermost array.
    EndArray,
    /// Emit an object name in source occurrence order.
    Key(JsString),
    /// Emit a scalar arena node.
    Scalar(NodeId),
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
            max_output_units: Limits::default().max_output_units,
        }
    }
}
/// A path segment's container type; numeric object names remain keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PathSegmentKind {
    /// Object property name.
    Key,
    /// Array index.
    Index,
}
/// Options for structural comparison, independent of parsing strictness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffOptions {
    /// Suppress right-only object keys and array additions.
    pub strict: bool,
    /// Per-array trimmed quadratic alignment product cap.
    pub array_align_budget: usize,
    /// Maximum UTF-16 units per trimmed side for text-diff orchestration.
    pub max_document_units: usize,
}
impl Default for DiffOptions {
    fn default() -> Self {
        Self {
            strict: false,
            array_align_budget: 1_000_000,
            max_document_units: 25 * 1024 * 1024,
        }
    }
}
