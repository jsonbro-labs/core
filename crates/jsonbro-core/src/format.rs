//! Pretty and compact text, produced from source occurrences.
//!
//! Output keeps duplicate keys and source order: it follows what was written,
//! not the later-wins value projection.

use crate::bounds::check_count;
use crate::document::Step;
use crate::lines::{Entry, LineBuilder};
use crate::text::write_json;
use crate::{
    format_number, CoreError, Document, FormatOptions, JsString, LineKind, NodeId, NodeKind,
    Resource, Scalar,
};
use std::sync::Arc;

/// Pretty-printed text and what sits on each of its lines.
///
/// Independent of the parsed [`Document`], which can be dropped once formatted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormattedDocument {
    pub(crate) text: JsString,
    /// Shared with every fold state made from this document.
    pub(crate) lines: Arc<Vec<Entry>>,
}
impl FormattedDocument {
    /// The formatted text, without a final newline.
    pub fn text(&self) -> &JsString {
        &self.text
    }
}

/// Pretty-print a document with one item per line.
///
/// Empty containers stay on one line. A document with several roots, which only a
/// root-level comma produces, is concatenated as the reference does. Output is
/// limited to `u32::MAX` units even when the options allow more.
///
/// ```
/// use jsonbro_core::{format, parse, FormatOptions, ParseOptions};
///
/// let document = parse(r#"{"a":[1.50,{}]}"#, &ParseOptions::default())?;
/// let options = FormatOptions {
///     indent: 4,
///     ..FormatOptions::default()
/// };
/// let formatted = format(&document, &options)?;
/// assert_eq!(
///     formatted.text().to_utf8()?,
///     "{\n    \"a\": [\n        1.5,\n        {}\n    ]\n}"
/// );
/// # Ok::<(), jsonbro_core::CoreError>(())
/// ```
pub fn format(
    document: &Document,
    options: &FormatOptions,
) -> Result<FormattedDocument, CoreError> {
    let limit = options.max_output_units.min(u32::MAX as usize);
    let mut out = Output::new(limit, Some(options.indent));
    out.lines.line(0, NodeId(0))?;
    out.document(document)?;
    // Both grew by doubling, and a formatted document is kept while it is on view.
    out.units.shrink_to_fit();
    out.lines.entries.shrink_to_fit();
    Ok(FormattedDocument {
        text: JsString::from_units(out.units),
        lines: Arc::new(out.lines.entries),
    })
}

/// Write a document with no optional whitespace.
pub fn minify(document: &Document, max_units: usize) -> Result<JsString, CoreError> {
    let mut out = Output::new(max_units, None);
    out.document(document)?;
    Ok(JsString::from_units(out.units))
}

struct Output {
    units: Vec<u16>,
    limit: usize,
    /// Spaces per level, or none for compact output, which has no lines.
    indent: Option<usize>,
    depth: usize,
    lines: LineBuilder,
}
impl Output {
    fn new(limit: usize, indent: Option<usize>) -> Self {
        Self {
            units: Vec::new(),
            limit,
            indent,
            depth: 0,
            lines: LineBuilder::default(),
        }
    }
    fn document(&mut self, document: &Document) -> Result<(), CoreError> {
        for step in document.walk() {
            match step {
                Step::Enter(id) => self.enter(document, id)?,
                Step::Leave(id) => self.leave(document, id)?,
            }
        }
        Ok(())
    }
    fn enter(&mut self, document: &Document, id: NodeId) -> Result<(), CoreError> {
        let node = &document.nodes[id.0];
        if let Some(parent) = node.parent {
            if document.nodes[parent.0].first_child != Some(id) {
                self.text(",")?;
            }
            if let Some(start) = self.newline()? {
                self.lines.child();
                self.lines.line(start, id)?;
            }
        }
        if let Some(key) = &node.key {
            let start = self.units.len();
            self.string(key)?;
            if self.indent.is_some() {
                self.lines.key(start..self.units.len());
                self.text(": ")?;
            } else {
                self.text(":")?;
            }
        }
        match &node.kind {
            NodeKind::Object => self.open("{", LineKind::Object, id),
            NodeKind::Array => self.open("[", LineKind::Array, id),
            NodeKind::Scalar(Scalar::Null) => self.text("null"),
            NodeKind::Scalar(Scalar::Boolean(true)) => self.text("true"),
            NodeKind::Scalar(Scalar::Boolean(false)) => self.text("false"),
            NodeKind::Scalar(Scalar::Number(value)) => self.text(&format_number(*value)),
            NodeKind::Scalar(Scalar::String(value)) => self.string(value),
        }
    }
    fn open(&mut self, bracket: &str, kind: LineKind, id: NodeId) -> Result<(), CoreError> {
        self.depth += 1;
        if self.indent.is_some() {
            self.lines.open(kind, id)?;
        }
        self.text(bracket)
    }
    fn leave(&mut self, document: &Document, id: NodeId) -> Result<(), CoreError> {
        let node = &document.nodes[id.0];
        self.depth -= 1;
        let start = if node.child_count > 0 {
            self.newline()?
        } else {
            None
        };
        if self.indent.is_some() {
            self.lines.close(start, id)?;
        }
        self.text(if node.kind == NodeKind::Object {
            "}"
        } else {
            "]"
        })
    }
    fn reserve(&mut self, additional: Option<usize>) -> Result<(), CoreError> {
        let requested = additional.and_then(|n| self.units.len().checked_add(n));
        check_count(Resource::Output, self.limit, requested)?;
        self.units
            .try_reserve(additional.unwrap_or(0))
            .map_err(|_| CoreError::Allocation)
    }
    /// Append ASCII or other short generated text.
    fn text(&mut self, text: &str) -> Result<(), CoreError> {
        self.reserve(Some(text.len()))?;
        self.units.extend(text.encode_utf16());
        Ok(())
    }
    fn string(&mut self, value: &JsString) -> Result<(), CoreError> {
        write_json(value.units(), &mut |run| {
            self.reserve(Some(run.len()))?;
            self.units.extend_from_slice(run);
            Ok(())
        })
    }
    /// Break the line and indent. Returns where the new line starts, or nothing for
    /// compact output.
    fn newline(&mut self) -> Result<Option<usize>, CoreError> {
        let Some(indent) = self.indent else {
            return Ok(None);
        };
        let spaces = self.depth.checked_mul(indent);
        self.reserve(spaces.and_then(|n| n.checked_add(1)))?;
        self.units.push(10);
        let start = self.units.len();
        self.units.resize(start + spaces.unwrap_or(0), 32);
        Ok(Some(start))
    }
}
