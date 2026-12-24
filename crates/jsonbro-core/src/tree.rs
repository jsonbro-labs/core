//! Reading formatted lines as tree nodes, by line or by path.

use crate::bounds::push;
use crate::lines::{children, Entry};
use crate::text::{to_integer, write_json};
use crate::tokenizer::Scanner;
use crate::{CoordinateSpace, CoreError, FormattedDocument, JsString, Limits, LineKind, Scalar};

/// The type of a tree node's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeType {
    /// An object.
    Object,
    /// An array.
    Array,
    /// A string.
    String,
    /// A number.
    Number,
    /// `true` or `false`.
    Boolean,
    /// `null`.
    Null,
}

/// One node as a tree shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode<'a> {
    /// The node's formatted line, which identifies it.
    pub line: usize,
    /// Nesting depth.
    pub depth: usize,
    /// Type of the value.
    pub node_type: NodeType,
    /// The decoded property name, which may be empty. Absent for array elements,
    /// roots, and names whose JSON spelling exceeds 65,535 units.
    pub key: Option<JsString>,
    /// Zero-based position of a node without a name; absent for the first root.
    pub index: Option<usize>,
    /// A scalar's JSON spelling; absent for a container. When a name is too long to
    /// be recorded in `key`, it is still part of this text, and the type reads as a
    /// string, as in the reference.
    pub value: Option<&'a [u16]>,
    /// Number of direct children.
    pub child_count: usize,
    /// Whether the node has children on lines of their own.
    pub expandable: bool,
}

impl FormattedDocument {
    /// Read a line as a tree node.
    ///
    /// A closing-bracket line is not a node and is an error, like a missing line. A
    /// view that lets one be selected, such as a search hit on a bracket, should first
    /// move to the container it closes, which is its [`Line::parent`](crate::Line).
    ///
    /// ```
    /// use jsonbro_core::{format, format_path, parse, FormatOptions, NodeType, ParseOptions};
    ///
    /// let document = parse(r#"{"users": [{"name": "Ada"}]}"#, &ParseOptions::default())?;
    /// let formatted = format(&document, &FormatOptions::default())?;
    /// let line = formatted
    ///     .line_for_path(&["users".into(), "0".into(), "name".into()])?
    ///     .expect("the path exists");
    /// let node = formatted.tree_node(line)?;
    /// assert_eq!(node.node_type, NodeType::String);
    /// assert_eq!(node.key, Some("name".into()));
    ///
    /// let path = formatted.path_for_line(line)?;
    /// assert_eq!(format_path(&path).to_utf8()?, "$.users[0].name");
    /// # Ok::<(), jsonbro_core::CoreError>(())
    /// ```
    pub fn tree_node(&self, line: usize) -> Result<TreeNode<'_>, CoreError> {
        let entry = self.node_entry(line)?;
        let key = entry.key();
        let value = match entry.kind {
            LineKind::Scalar => Some(self.scalar_text(line, entry)),
            _ => None,
        };
        Ok(TreeNode {
            line,
            depth: entry.depth as usize,
            node_type: match (entry.kind, value) {
                (LineKind::Object, _) => NodeType::Object,
                (LineKind::Array, _) => NodeType::Array,
                // The text is our own output, so its first unit decides.
                (_, Some([34, ..])) => NodeType::String,
                (_, Some([116 | 102, ..])) => NodeType::Boolean,
                (_, Some([110, ..])) => NodeType::Null,
                _ => NodeType::Number,
            },
            index: (key.is_none() && line > 0).then_some(entry.ordinal as usize),
            key: match key {
                Some(span) => Some(decode_name(&self.text.units()[span])?),
                None => None,
            },
            value,
            child_count: entry.child_count as usize,
            expandable: entry.is_foldable(),
        })
    }

    /// The line at a path of property names and array positions.
    ///
    /// The container decides how a segment is read, so an object may have a property
    /// named `0`. Positions follow JavaScript's `Number`, so `01` and `0x1` both mean
    /// one. The first of several equal names is found.
    pub fn line_for_path(&self, path: &[JsString]) -> Result<Option<usize>, CoreError> {
        let mut line = 0;
        for segment in path {
            match self.child(line, segment)? {
                Some(child) => line = child,
                None => return Ok(None),
            }
        }
        Ok(Some(line))
    }

    fn child(&self, parent: usize, segment: &JsString) -> Result<Option<usize>, CoreError> {
        let container = &self.lines[parent];
        let mut lines = children(&self.lines, parent);
        if container.kind == LineKind::Array {
            let position =
                to_integer(segment.units()).filter(|&n| n < container.child_count as usize);
            return Ok(position.and_then(|n| lines.nth(n)));
        }
        let mut name = Vec::new();
        write_json(segment.units(), &mut |run| {
            name.try_reserve(run.len())
                .map_err(|_| CoreError::Allocation)?;
            name.extend_from_slice(run);
            Ok(())
        })?;
        Ok(lines.find(|&line| {
            self.lines[line]
                .key()
                .is_some_and(|span| self.text.units()[span] == name)
        }))
    }

    /// The path of a node, from the root.
    ///
    /// Equal property names in one object share a path, so
    /// [`line_for_path`](Self::line_for_path) may lead back to an earlier node.
    pub fn path_for_line(&self, line: usize) -> Result<Vec<JsString>, CoreError> {
        let mut entry = self.node_entry(line)?;
        let mut path = Vec::new();
        while entry.depth > 0 {
            let parent = &self.lines[entry.parent as usize];
            let segment = match entry.key() {
                _ if parent.kind == LineKind::Array => JsString::from(entry.ordinal.to_string()),
                Some(span) => decode_name(&self.text.units()[span])?,
                None => JsString::default(),
            };
            push(&mut path, segment)?;
            entry = parent;
        }
        path.reverse();
        Ok(path)
    }

    /// A node's formatted text, with its property name, as if it were not indented.
    ///
    /// Whole lines are copied. Where a root-level comma put the next root on this
    /// one's last line, that root's opening bracket is included.
    pub fn subtree_text(&self, line: usize) -> Result<JsString, CoreError> {
        let entry = self.node_entry(line)?;
        self.dedent(line, entry, self.content_start(line))
    }

    /// A node's formatted value, without its property name.
    ///
    /// Covers the same lines as [`subtree_text`](Self::subtree_text). A scalar whose
    /// name is too long to be recorded keeps it, as [`TreeNode::value`] does.
    pub fn value_text(&self, line: usize) -> Result<JsString, CoreError> {
        let entry = self.node_entry(line)?;
        if entry.kind == LineKind::Scalar {
            return crate::bounds::copy_units(self.scalar_text(line, entry));
        }
        let start = if entry.key_units > 0 {
            // A name is always followed by a colon and one space.
            (entry.key_start + entry.key_units) as usize + 2
        } else {
            self.content_start(line)
        };
        self.dedent(line, entry, start)
    }

    fn node_entry(&self, line: usize) -> Result<&Entry, CoreError> {
        self.entry(line)
            .ok()
            .filter(|entry| entry.kind != LineKind::Closer)
            .ok_or(CoreError::InvalidLine(line))
    }

    /// Where a line's text begins after its indent.
    fn content_start(&self, line: usize) -> usize {
        let span = self.line_span(line);
        let indent = self.text.units()[span.clone()]
            .iter()
            .take_while(|&&unit| unit == 32)
            .count();
        span.start + indent
    }

    fn scalar_text(&self, line: usize, entry: &Entry) -> &[u16] {
        let start = entry
            .key()
            .map_or_else(|| self.content_start(line), |span| span.end + 2);
        without_comma(&self.text.units()[start..self.line_span(line).end])
    }

    /// Text from `start` to the end of the node, removing its indent from each line.
    fn dedent(&self, line: usize, entry: &Entry, start: usize) -> Result<JsString, CoreError> {
        let indent = self.content_start(line) - self.line_span(line).start;
        let last = line.max(entry.fold_end as usize);
        let text = without_comma(&self.text.units()[start..self.line_span(last).end]);
        let mut out = Vec::new();
        out.try_reserve_exact(text.len())
            .map_err(|_| CoreError::Allocation)?;
        // Strings hold no raw newline, and inner lines are indented at least as far.
        for (index, row) in text.split(|&unit| unit == 10).enumerate() {
            if index == 0 {
                out.extend_from_slice(row);
            } else {
                out.push(10);
                out.extend_from_slice(row.get(indent..).unwrap_or_default());
            }
        }
        Ok(JsString::from_units(out))
    }
}

/// Spell a path the way most tools accept it, such as `$.users[3].email`.
///
/// For display: a property named `3` is spelled like a position.
pub fn format_path(path: &[JsString]) -> JsString {
    let mut out = vec![36];
    for segment in path {
        let units = segment.units();
        let digit = |unit: &u16| (48..=57).contains(unit);
        let letter = |unit: &u16| matches!(unit, 36 | 65..=90 | 95 | 97..=122);
        if !units.is_empty() && units.iter().all(digit) {
            out.push(91);
            out.extend_from_slice(units);
            out.push(93);
        } else if units.first().is_some_and(letter) && units.iter().all(|u| letter(u) || digit(u)) {
            out.push(46);
            out.extend_from_slice(units);
        } else {
            out.push(91);
            out.extend(segment.to_json().encode_utf16());
            out.push(93);
        }
    }
    JsString::from_units(out)
}

fn without_comma(text: &[u16]) -> &[u16] {
    text.strip_suffix(&[44]).unwrap_or(text)
}

/// Decode a property name this crate spelled.
fn decode_name(spelling: &[u16]) -> Result<JsString, CoreError> {
    let limits = Limits::default();
    let token = Scanner::new(spelling, &limits, CoordinateSpace::Original)?.next_token()?;
    match token.value {
        Some(Scalar::String(name)) => Ok(name),
        _ => Ok(JsString::default()),
    }
}
