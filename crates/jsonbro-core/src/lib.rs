//! Portable JSONBro data types and processing primitives.
//!
//! Strings and source spans use UTF-16 code units for JavaScript compatibility.
//! No filesystem, network, process, thread, or global mutable state is required.
//! The migration is incremental; consult `docs/migration/PLAN.md` for feature status.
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
mod lines;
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
pub use lines::{Line, LineKind};
pub use parser::{parse, parse_bytes, parse_utf16};
pub use patch::apply;
pub use records::{parse_records, parse_records_bytes, parse_records_utf16, Record};
pub use search::{SearchMatch, SearchResult};
pub use text::{format_number, JsString};
pub use tokenizer::{tokenize_utf16, Tokenization};
pub use tree::{format_path, NodeType, TreeNode};
pub use types::*;
pub use value::{project_value, Value, ValueRef};
