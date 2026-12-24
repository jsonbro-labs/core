//! What sits on each line of formatted text.
//!
//! A formatted line is the identity of a tree node: text, tree and graph views all
//! address the same table. Lines are zero-based and belong to one formatted document.

use crate::bounds::push;
use crate::{CoreError, FormattedDocument, NodeId};
use std::ops::Range;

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
