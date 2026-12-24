//! What sits on each line of formatted text.
//!
//! A formatted line is the identity of a tree node: text, tree and graph views all
//! address the same table. Lines are zero-based and belong to one formatted document.

use crate::bounds::push;
use crate::{CoreError, FormattedDocument, JsString, NodeId};
use std::ops::Range;
use std::sync::Arc;

/// Longest encoded property name the reference records. A longer one is treated as
/// absent, which its views then show as an unnamed line.
const MAX_KEY_UNITS: u32 = 0xffff;

/// What a formatted line holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// A scalar value.
    Scalar,
    /// An object, opened here and possibly closed on a later line.
    Object,
    /// An array, opened here and possibly closed on a later line.
    Array,
    /// The closing bracket of a container that spans several lines. Not a node.
    Closer,
}

/// Everything recorded about one formatted line. Offsets are UTF-16 units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// What the line holds.
    pub kind: LineKind,
    /// The line's text, with its indent but without its newline.
    pub span: Range<usize>,
    /// Nesting depth; a closer has its container's depth.
    pub depth: usize,
    /// The enclosing container's line, or for a closer the container it closes.
    pub parent: Option<usize>,
    /// The closing line of a container that spans several lines and can be folded.
    pub fold_end: Option<usize>,
    /// Direct children of a container; zero otherwise.
    pub child_count: usize,
    /// Zero-based position among the parent's children; zero for a closer.
    pub ordinal: usize,
    /// The property name's JSON spelling, with quotes. Absent for array elements,
    /// roots, closers, and names whose spelling exceeds 65,535 units.
    pub key: Option<Range<usize>>,
    /// The syntax node, for looking up its source span in the parsed document.
    pub node: NodeId,
}

/// Compact storage. Text never exceeds `u32::MAX` units, and lines, nodes and
/// children each take at least one unit, so every column fits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub start: u32,
    pub depth: u32,
    pub kind: LineKind,
    /// Zero when nothing folds here: line zero never closes a container.
    pub fold_end: u32,
    pub child_count: u32,
    pub ordinal: u32,
    /// The enclosing container, or a closer's own. Line zero refers to itself.
    pub parent: u32,
    pub key_start: u32,
    /// The full length, before the reference's cutoff.
    pub key_units: u32,
    pub node: NodeId,
}
impl Entry {
    pub(crate) fn key(&self) -> Option<Range<usize>> {
        let start = self.key_start as usize;
        (1..=MAX_KEY_UNITS)
            .contains(&self.key_units)
            .then(|| start..start + self.key_units as usize)
    }
    pub(crate) fn is_foldable(&self) -> bool {
        self.fold_end > 0
    }
}

/// A formatted line as plain numbers, for [`FormattedDocument::from_rows`]. What each
/// one means is private to the version of the crate that made it.
pub type LineRow = [u32; 10];

impl Entry {
    fn to_row(&self) -> LineRow {
        let kind = match self.kind {
            LineKind::Scalar => 0,
            LineKind::Object => 1,
            LineKind::Array => 2,
            LineKind::Closer => 3,
        };
        [
            self.start,
            self.depth,
            kind,
            self.fold_end,
            self.child_count,
            self.ordinal,
            self.parent,
            self.key_start,
            self.key_units,
            self.node.0 as u32,
        ]
    }
    fn from_row(row: LineRow) -> Option<Self> {
        let [start, depth, kind, fold_end, child_count, ordinal, parent, key_start, key_units, node] =
            row;
        Some(Self {
            start,
            depth,
            kind: match kind {
                0 => LineKind::Scalar,
                1 => LineKind::Object,
                2 => LineKind::Array,
                3 => LineKind::Closer,
                _ => return None,
            },
            fold_end,
            child_count,
            ordinal,
            parent,
            key_start,
            key_units,
            node: NodeId(node as _),
        })
    }
    fn is_container(&self) -> bool {
        matches!(self.kind, LineKind::Object | LineKind::Array)
    }
}

/// Lines of a container's direct children, stepping over each subtree whole.
pub(crate) fn children(lines: &[Entry], parent: usize) -> impl Iterator<Item = usize> + '_ {
    let end = lines[parent].fold_end as usize;
    let within = move |line: usize| (line < end).then_some(line);
    std::iter::successors(within(parent + 1), move |&line| {
        within((lines[line].fold_end as usize).max(line) + 1)
    })
}

/// Records lines while the formatter writes them.
#[derive(Default)]
pub(crate) struct LineBuilder {
    pub entries: Vec<Entry>,
    /// Open containers: the opening line and the children written so far.
    open: Vec<(u32, u32)>,
}
impl LineBuilder {
    /// Start a line. Offsets were checked against the output limit already.
    pub(crate) fn line(&mut self, start: usize, node: NodeId) -> Result<(), CoreError> {
        let entry = Entry {
            start: start as u32,
            depth: self.open.len() as u32,
            kind: LineKind::Scalar,
            fold_end: 0,
            child_count: 0,
            ordinal: self.open.last().map_or(0, |&(_, count)| count - 1),
            parent: self.open.last().map_or(0, |&(line, _)| line),
            key_start: 0,
            key_units: 0,
            node,
        };
        push(&mut self.entries, entry)
    }
    /// Count a child of the innermost container, before starting its line.
    pub(crate) fn child(&mut self) {
        if let Some((_, count)) = self.open.last_mut() {
            *count += 1;
        }
    }
    pub(crate) fn key(&mut self, span: Range<usize>) {
        if let Some(entry) = self.entries.last_mut() {
            entry.key_start = span.start as u32;
            entry.key_units = span.len() as u32;
        }
    }
    /// Open a container on the current line. A further root shares the line on
    /// which the previous root ended, and takes it over.
    pub(crate) fn open(&mut self, kind: LineKind, node: NodeId) -> Result<(), CoreError> {
        let line = self.entries.len().saturating_sub(1) as u32;
        if let Some(entry) = self.entries.last_mut() {
            entry.kind = kind;
            entry.node = node;
        }
        push(&mut self.open, (line, 0))
    }
    /// Close the innermost container. `start` is its closer's line, when it has one.
    pub(crate) fn close(&mut self, start: Option<usize>, node: NodeId) -> Result<(), CoreError> {
        let Some((opener, count)) = self.open.pop() else {
            return Ok(());
        };
        self.entries[opener as usize].child_count = count;
        if let Some(start) = start {
            self.entries[opener as usize].fold_end = self.entries.len() as u32;
            self.line(start, node)?;
            if let Some(entry) = self.entries.last_mut() {
                entry.kind = LineKind::Closer;
                entry.ordinal = 0;
                entry.parent = opener;
            }
        }
        Ok(())
    }
}

impl FormattedDocument {
    /// Number of formatted lines, including closers. Never zero.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Everything recorded about a line.
    pub fn line(&self, line: usize) -> Result<Line, CoreError> {
        let entry = self.entry(line)?;
        let closer = entry.kind == LineKind::Closer;
        Ok(Line {
            kind: entry.kind,
            span: self.line_span(line),
            depth: entry.depth as usize,
            parent: (closer || entry.depth > 0).then_some(entry.parent as usize),
            fold_end: entry.is_foldable().then_some(entry.fold_end as usize),
            child_count: entry.child_count as usize,
            ordinal: entry.ordinal as usize,
            key: entry.key(),
            node: entry.node,
        })
    }

    /// A line's text, with its indent but without its newline.
    pub fn line_text(&self, line: usize) -> Result<&[u16], CoreError> {
        self.entry(line)?;
        Ok(&self.text.units()[self.line_span(line)])
    }

    /// Lines as plain numbers, ignoring lines past the end. All of them and the text
    /// rebuild the document elsewhere, such as in another thread that shares no memory
    /// with this one.
    pub fn rows(&self, lines: Range<usize>) -> impl ExactSizeIterator<Item = LineRow> + '_ {
        let end = lines.end.min(self.lines.len());
        self.lines[lines.start.min(end)..end]
            .iter()
            .map(Entry::to_row)
    }

    /// Rebuild a document from its text and its [`rows`](Self::rows).
    ///
    /// Rows that do not nest as formatting nests them, or do not fit the text, are refused
    /// with the line they are for. Whether the text says what they say is not checked.
    ///
    /// ```
    /// use jsonbro_core::{format, parse, FormatOptions, FormattedDocument, ParseOptions};
    ///
    /// let document = parse(r#"{"a": [1, 2]}"#, &ParseOptions::default())?;
    /// let formatted = format(&document, &FormatOptions::default())?;
    /// let rows = formatted.rows(0..formatted.line_count());
    /// let copy = FormattedDocument::from_rows(formatted.text().clone(), rows)?;
    /// assert_eq!(copy, formatted);
    /// # Ok::<(), jsonbro_core::CoreError>(())
    /// ```
    pub fn from_rows(
        text: JsString,
        rows: impl IntoIterator<Item = LineRow>,
    ) -> Result<Self, CoreError> {
        let rows = rows.into_iter();
        let mut lines: Vec<Entry> = Vec::new();
        lines
            .try_reserve_exact(rows.size_hint().0)
            .map_err(|_| CoreError::Allocation)?;
        for row in rows {
            let entry = Entry::from_row(row).ok_or(CoreError::InvalidLine(lines.len()))?;
            push(&mut lines, entry)?;
        }
        if lines.is_empty() {
            return Err(CoreError::InvalidLine(0));
        }
        let document = Self {
            text,
            lines: Arc::new(lines),
        };
        match document.misfit()? {
            Some(line) => Err(CoreError::InvalidLine(line)),
            None => Ok(document),
        }
    }

    /// The first line that formatting could not have written like this, found by opening
    /// and closing containers again. Everything that reads a document relies on it.
    fn misfit(&self) -> Result<Option<usize>, CoreError> {
        // As in `LineBuilder`: the opening line and the children seen so far.
        let mut open: Vec<(usize, u32)> = Vec::new();
        let fold_end = |line: usize| self.lines[line].fold_end as usize;
        for (line, entry) in self.lines.iter().enumerate() {
            let nested = match open.pop_if(|(opener, _)| fold_end(*opener) == line) {
                Some((opener, count)) => {
                    // The next root takes over the line on which the previous one closed.
                    let taken = open.is_empty() && entry.is_container();
                    (entry.kind == LineKind::Closer || taken)
                        && self.lines[opener].child_count == count
                        && (entry.parent as usize, entry.ordinal) == (opener, 0)
                }
                None => {
                    let place = match open.last_mut() {
                        Some((opener, count)) => {
                            *count += 1;
                            Some((*opener, *count - 1))
                        }
                        None => (line == 0).then_some((0, 0)),
                    };
                    entry.kind != LineKind::Closer
                        && place == Some((entry.parent as usize, entry.ordinal))
                }
            };
            let around = open
                .last()
                .map_or(self.lines.len(), |&(opener, _)| fold_end(opener));
            let folds = if entry.is_foldable() {
                entry.is_container() && (line + 2..around).contains(&fold_end(line))
            } else {
                entry.child_count == 0
            };
            if !nested || !folds || entry.depth as usize != open.len() || !self.text_fits(line) {
                return Ok(Some(line));
            }
            if entry.is_foldable() {
                push(&mut open, (line, 0))?;
            }
        }
        Ok(None)
    }

    /// Whether a line and its name lie within the text, given that earlier lines do.
    fn text_fits(&self, line: usize) -> bool {
        let entry = &self.lines[line];
        let start = entry.start as usize;
        let starts = if line == 0 {
            start == 0
        } else {
            self.lines[line - 1].start < entry.start
                && self.text.units().get(start - 1) == Some(&10)
        };
        let end = match self.lines.get(line + 1) {
            Some(next) => (next.start as usize).saturating_sub(1),
            None => self.text.len(),
        };
        // A name is followed by a colon, a space and a value. The sum may not fit 32 bits.
        let name_end = u64::from(entry.key_start) + u64::from(entry.key_units) + 2;
        let named =
            entry.key_units == 0 || entry.key_start >= entry.start && name_end <= end as u64;
        starts && start <= end && end <= self.text.len() && named
    }

    pub(crate) fn entry(&self, line: usize) -> Result<&Entry, CoreError> {
        self.lines.get(line).ok_or(CoreError::InvalidLine(line))
    }

    /// Text of an existing line.
    pub(crate) fn line_span(&self, line: usize) -> Range<usize> {
        let end = self
            .lines
            .get(line + 1)
            .map_or(self.text.len(), |next| next.start as usize - 1);
        self.lines[line].start as usize..end
    }
}
