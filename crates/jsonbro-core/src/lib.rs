//! Portable JSONBro data types and processing primitives.
//!
//! Strings and source spans use UTF-16 code units for JavaScript compatibility.
//! No filesystem, network, process, thread, or global mutable state is required.
//! The migration is incremental; consult `docs/migration/PLAN.md` for feature status.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod document;
mod error;
mod text;
mod tokenizer;
mod types;
mod value;

pub use document::{Document, NodeId, NodeRef};
pub use error::{CoreError, Resource, ResourceLimit};
pub use text::{format_number, JsString};
pub use tokenizer::{tokenize_utf16, Tokenization};
pub use types::*;
pub use value::{DiffKind, DiffOperation, Value};
