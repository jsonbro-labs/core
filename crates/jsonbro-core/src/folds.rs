//! Which lines are folded away, and which row shows which line.

use crate::lines::Entry;
use crate::{bounds::push, CoreError, FormattedDocument, LineKind};
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

/// Whether closing-bracket lines are rows of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosingLines {
    /// Show them, as formatted text does.
    Show,
    /// Hide them, as a tree does.
    Hide,
}

/// The folded state of one view over a formatted document.
///
/// Everything starts expanded. Views fold independently, and a fold state stays
/// tied to the document it was made from.
///
/// ```
/// use jsonbro_core::{format, parse, ClosingLines, Folds, FormatOptions, ParseOptions};
///
/// let document = parse(r#"{"a": [1, 2], "b": 3}"#, &ParseOptions::default())?;
/// let formatted = format(&document, &FormatOptions::default())?;
/// let mut folds = Folds::new(&formatted, ClosingLines::Hide)?;
/// assert_eq!(folds.lines_at(0..10).collect::<Vec<_>>(), [0, 1, 2, 3, 5]);
///
/// // Line 1 is `"a": [`.
/// folds.toggle(1)?;
/// assert_eq!(folds.lines_at(0..10).collect::<Vec<_>>(), [0, 1, 5]);
/// # Ok::<(), jsonbro_core::CoreError>(())
/// ```
#[derive(Debug, Clone)]
pub struct Folds {
    pub(crate) lines: Arc<Vec<Entry>>,
    closers: ClosingLines,
    /// Containers at this depth or deeper are collapsed.
    collapse_depth: Option<usize>,
    /// Lines whose state is the opposite of what `collapse_depth` says.
    toggled: HashSet<usize>,
    /// Ascending, separated by at least one visible line.
    hidden: Vec<Hidden>,
    visible: usize,
}

#[derive(Debug, Clone, Copy)]
struct Hidden {
    first: u32,
    last: u32,
    /// Lines hidden by earlier ranges.
    before: u32,
}
impl Hidden {
    /// Lines hidden by this range and all earlier ones.
    fn through(self) -> usize {
        (self.before + (self.last - self.first) + 1) as usize
    }
}

impl Folds {
    /// A fully expanded view of a document.
    pub fn new(document: &FormattedDocument, closers: ClosingLines) -> Result<Self, CoreError> {
        let mut folds = Self {
            lines: Arc::clone(&document.lines),
            closers,
            collapse_depth: None,
            toggled: HashSet::new(),
            hidden: Vec::new(),
            visible: 0,
        };
        folds.reindex()?;
        Ok(folds)
    }

    /// Whether a line is set to be collapsed. Only meaningful for a line that can
    /// fold: the depth rule applies to every line, as in the reference.
    pub fn is_collapsed(&self, line: usize) -> bool {
        let Some(entry) = self.lines.get(line) else {
            return false;
        };
        let by_depth = self
            .collapse_depth
            .is_some_and(|depth| entry.depth as usize >= depth);
        by_depth != self.toggled.contains(&line)
    }

    /// Number of rows on view.
    pub fn visible_count(&self) -> usize {
        self.visible
    }

    /// Number of separate hidden stretches, which decides what lookups cost.
    pub fn hidden_range_count(&self) -> usize {
        self.hidden.len()
    }

    /// Fold or unfold one container. Other lines are left alone.
    pub fn toggle(&mut self, line: usize) -> Result<(), CoreError> {
        if !self.lines.get(line).is_some_and(Entry::is_foldable) {
            return Ok(());
        }
        self.flip(line);
        self.reindex()
    }

    /// Collapse containers at `depth` or deeper and open the rest.
    pub fn collapse_below_depth(&mut self, depth: usize) -> Result<(), CoreError> {
        self.collapse_depth = Some(depth);
        self.toggled.clear();
        self.reindex()
    }

    /// Collapse every container.
    pub fn collapse_all(&mut self) -> Result<(), CoreError> {
        self.collapse_below_depth(0)
    }

    /// Open every container.
    pub fn expand_all(&mut self) -> Result<(), CoreError> {
        self.collapse_depth = None;
        self.toggled.clear();
        self.reindex()
    }

    /// Open every fold that hides a line. Returns whether there were any.
    ///
    /// Only lines of the root on line zero can be exposed, as in the reference. Other
    /// roots exist only where a comma follows the first one.
    pub fn expose(&mut self, line: usize) -> Result<bool, CoreError> {
        let mut folded = self.ancestors(line);
        folded.retain(|&ancestor| self.is_collapsed(ancestor));
        for &ancestor in &folded {
            self.flip(ancestor);
        }
        if !folded.is_empty() {
            self.reindex()?;
        }
        Ok(!folded.is_empty())
    }

    /// The innermost collapsed container around a line, within the root on line zero.
    pub fn fold_hiding(&self, line: usize) -> Option<usize> {
        self.ancestors(line)
            .into_iter()
            .find(|&ancestor| self.is_collapsed(ancestor))
    }

    /// The line shown at a row.
    pub fn line_at(&self, row: usize) -> Option<usize> {
        if row >= self.visible {
            return None;
        }
        let ranges = self
            .hidden
            .partition_point(|range| (range.first - range.before) as usize <= row);
        Some(row + self.hidden_through(ranges))
    }

    /// The row showing a line, unless it is hidden or does not exist.
    pub fn row_at(&self, line: usize) -> Option<usize> {
        if line >= self.lines.len() {
            return None;
        }
        let ranges = self
            .hidden
            .partition_point(|range| range.first as usize <= line);
        match ranges.checked_sub(1).map(|last| self.hidden[last]) {
            Some(range) if line <= range.last as usize => None,
            _ => Some(line - self.hidden_through(ranges)),
        }
    }

    /// Lines shown at a range of rows, ignoring rows past the end.
    pub fn lines_at(&self, rows: Range<usize>) -> impl Iterator<Item = usize> + '_ {
        (rows.start..rows.end.min(self.visible)).filter_map(|row| self.line_at(row))
    }

    /// Lines hidden by the first `ranges` ranges.
    fn hidden_through(&self, ranges: usize) -> usize {
        ranges
            .checked_sub(1)
            .map_or(0, |last| self.hidden[last].through())
    }

    fn flip(&mut self, line: usize) {
        if !self.toggled.remove(&line) {
            self.toggled.insert(line);
        }
    }

    /// Containers around a line, innermost first.
    ///
    /// The reference searches down from line zero only, so lines of a root that starts
    /// further on have none.
    fn ancestors(&self, line: usize) -> Vec<usize> {
        let mut ancestors = Vec::new();
        let mut current = line;
        while let Some(entry) = self.lines.get(current).filter(|_| current > 0) {
            current = entry.parent as usize;
            if (self.lines[current].fold_end as usize) < line {
                return Vec::new();
            }
            ancestors.push(current);
        }
        ancestors
    }

    /// Rebuild the hidden ranges in one pass, stepping over collapsed containers.
    fn reindex(&mut self) -> Result<(), CoreError> {
        let mut hidden: Vec<Hidden> = Vec::new();
        let mut line = 0;
        while let Some(entry) = self.lines.get(line) {
            let (first, last) = if entry.is_foldable() && self.is_collapsed(line) {
                (line as u32 + 1, entry.fold_end)
            } else if self.closers == ClosingLines::Hide && entry.kind == LineKind::Closer {
                (line as u32, line as u32)
            } else {
                line += 1;
                continue;
            };
            match hidden.last_mut() {
                Some(range) if first <= range.last + 1 => range.last = last,
                _ => {
                    let before = hidden.last().map_or(0, |range| range.through() as u32);
                    push(
                        &mut hidden,
                        Hidden {
                            first,
                            last,
                            before,
                        },
                    )?;
                }
            }
            line = last as usize + 1;
        }
        self.visible = self.lines.len() - hidden.last().map_or(0, |range| range.through());
        self.hidden = hidden;
        Ok(())
    }
}
