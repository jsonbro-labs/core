use serde::{Deserialize, Serialize};
use std::fmt;

/// The resource whose configured limit was exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Resource {
    /// UTF-16 input code units.
    Input,
    /// Arena nodes.
    Nodes,
    /// Open container depth.
    Depth,
    /// Scanner tokens.
    Tokens,
    /// Repair diagnostics.
    Repairs,
    /// UTF-16 output code units.
    Output,
    /// Auxiliary algorithm work/allocation units.
    Work,
}

/// An observed configured resource bound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceLimit {
    /// Resource being bounded.
    pub resource: Resource,
    /// Configured maximum.
    pub limit: usize,
    /// Requested count, when representable.
    pub requested: Option<usize>,
}

/// A controlled failure while processing input or validating an operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoreError {
    /// Byte ingress contains invalid UTF-8 at this byte offset.
    InvalidUtf8 {
        /// First invalid byte.
        offset: usize,
    },
    /// UTF-16 contains an isolated surrogate and strict UTF-8 was requested.
    InvalidUtf16,
    /// A finite integer/range configuration is invalid.
    InvalidOptions(String),
    /// A document-local node index is outside the arena.
    InvalidNode(usize),
    /// A formatted line does not exist, or is a closing bracket where a node is
    /// required.
    InvalidLine(usize),
    /// A path has no matching value.
    InvalidPath,
    /// A patch is inconsistent with its original document.
    InvalidPatch(String),
    /// A regular expression cannot be compiled.
    InvalidPattern(String),
    /// Configured count/output/work limit was exceeded.
    Limit(ResourceLimit),
    /// A fallible allocation failed. This does not cover every allocator failure.
    Allocation,
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUtf8 { offset } => write!(f, "invalid UTF-8 at byte {offset}"),
            Self::InvalidUtf16 => f.write_str("isolated UTF-16 surrogate"),
            Self::InvalidOptions(s) => write!(f, "invalid options: {s}"),
            Self::InvalidNode(id) => write!(f, "invalid node index {id}"),
            Self::InvalidLine(line) => write!(f, "no node on formatted line {line}"),
            Self::InvalidPath => f.write_str("path not found"),
            Self::InvalidPatch(s) => write!(f, "invalid patch: {s}"),
            Self::InvalidPattern(s) => write!(f, "invalid regular expression: {s}"),
            Self::Limit(limit) => write!(f, "{:?} limit {} exceeded", limit.resource, limit.limit),
            Self::Allocation => f.write_str("allocation failed"),
        }
    }
}
impl std::error::Error for CoreError {}
