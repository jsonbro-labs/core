//! Reads JSON as people write it, repairs it, and lets a frontend show, search, compare
//! and change it.
//!
//! ```
//! use jsonbro_core::{format, parse, FormatOptions, ParseOptions, SearchOptions};
//!
//! // Text to a document, with a report of what was repaired.
//! let document = parse("{name: 'Ada', tags: [1, 2,]}", &ParseOptions::default())?;
//! assert_eq!(document.repairs().len(), 3);
//!
//! // A document to formatted text, whose lines are the nodes of a tree.
//! let formatted = format(&document, &FormatOptions::default())?;
//! assert_eq!(formatted.line_text(1)?, "  \"name\": \"Ada\",".encode_utf16().collect::<Vec<_>>());
//! assert_eq!(formatted.tree_node(2)?.child_count, 2);
//!
//! let found = formatted.search(&"ada".into(), &SearchOptions::default())?;
//! assert_eq!(found.matches[0].line, 1);
//! # Ok::<(), jsonbro_core::CoreError>(())
//! ```
//!
//! | To | Start with |
//! |---|---|
//! | read and repair text, bytes or one document per line | [`parse`], [`parse_bytes`], [`parse_records`] |
//! | write it again | [`format()`], [`minify`] |
//! | show a tree | [`FormattedDocument::tree_node`], [`Folds`], [`FormattedDocument::line_tokens`] |
//! | show a graph | [`Folds::graph`] |
//! | search | [`FormattedDocument::search`] |
//! | compare and change | [`project_value`], [`compare`], [`apply`], [`Value::to_document`] |
//!
//! Text is in UTF-16 units, and so are all positions, as in JavaScript. Every operation
//! has limits and returns a [`CoreError`] past them. Nothing here uses files, the network,
//! threads or global state, and everything builds for WebAssembly.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod align;
mod bounds;
mod diff;
mod document;
mod error;
mod folds;
mod format;
mod graph;
mod highlight;
mod lines;
mod nodes;
mod number;
mod parser;
mod patch;
mod records;
mod regex;
mod search;
mod strict;
mod text;
mod tokenizer;
mod tree;
mod types;
mod value;

pub use diff::{compare, Change, DiffOperation, PathSegment};
pub use document::{Document, NodeId, NodeRef};
pub use error::{CoreError, Resource, ResourceLimit};
pub use folds::{ClosingLines, Folds};
pub use format::{format, minify, FormattedDocument};
pub use graph::{Graph, GraphEdge, GraphNode};
pub use highlight::{LineToken, LineTokenKind};
pub use lines::{Line, LineKind, LineRow};
pub use number::LongNumber;
pub use parser::{parse, parse_bytes, parse_string, parse_utf16};
pub use patch::apply;
pub use records::{parse_records, parse_records_bytes, parse_records_utf16, Record};
pub use search::{SearchMatch, SearchResult};
pub use text::{format_number, JsString};
pub use tokenizer::{tokenize_utf16, Tokenization};
pub use tree::{format_path, NodeType, TreeNode};
pub use types::*;
pub use value::{project_value, Value, ValueRef};

/// Runs the examples of the README with the other documentation tests.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct Readme;
