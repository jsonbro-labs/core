//! The document as nodes and links, up to a budget.
//!
//! Which nodes to draw and how they connect; where to draw them is the frontend's.

use crate::bounds::push;
use crate::{lines, CoreError, Folds, FormattedDocument, LineKind};

/// One node of a [`Graph`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphNode {
    /// The node's formatted line, which identifies it.
    pub line: usize,
    /// Nesting depth.
    pub depth: usize,
    /// What [`Folds::is_collapsed`] says. Only meaningful for an expandable node.
    pub collapsed: bool,
    /// Whether the node has children, drawn or not.
    pub expandable: bool,
}

/// A link from a container to one of its direct children, as formatted lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphEdge {
    /// The container.
    pub from: usize,
    /// The child.
    pub to: usize,
}

/// The nodes a view shows, connected in one tree from the root on line zero.
///
/// Other roots, which only a root-level comma produces, are not part of it. A root
/// that shares line zero with earlier ones is the one drawn.
///
/// The reference's layout needs nothing else. Nodes without an outgoing edge take
/// slots 0, 1, 2 and so on, in order. Going backwards, each other node takes the
/// midpoint of its first and last child. Slots are rows and depths are columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graph {
    /// Nodes in document order.
    pub nodes: Vec<GraphNode>,
    /// Links grouped by container, containers and children in document order.
    pub edges: Vec<GraphEdge>,
    /// Whether the budget left out children of an open container.
    pub truncated: bool,
}
impl Graph {
    /// The budget the reference draws with.
    pub const DEFAULT_BUDGET: usize = 2000;
}

impl Folds {
    /// The nodes on view, at most `budget` of them, and their links.
    ///
    /// A container claims all its children before any of them claims its own, so a
    /// tight budget keeps siblings together. Both time and memory are bounded by the
    /// budget, however large the document. A budget of zero gives an empty graph,
    /// which does not count as truncated.
    ///
    /// ```
    /// use jsonbro_core::{format, parse, ClosingLines, Folds, FormatOptions, Graph, ParseOptions};
    ///
    /// let document = parse(r#"{"a": [1], "b": 2}"#, &ParseOptions::default())?;
    /// let formatted = format(&document, &FormatOptions::default())?;
    /// let graph = Folds::new(&formatted, ClosingLines::Hide)?.graph(Graph::DEFAULT_BUDGET)?;
    /// let links: Vec<_> = graph.edges.iter().map(|edge| (edge.from, edge.to)).collect();
    /// assert_eq!(links, [(0, 1), (0, 4), (1, 2)]);
    /// assert!(!graph.truncated);
    /// # Ok::<(), jsonbro_core::CoreError>(())
    /// ```
    pub fn graph(&self, budget: usize) -> Result<Graph, CoreError> {
        let mut graph = Graph {
            nodes: Vec::new(),
            edges: Vec::new(),
            truncated: false,
        };
        let Some(mut remaining) = budget.checked_sub(1) else {
            return Ok(graph);
        };
        let mut pending = Vec::new();
        push(&mut pending, 0)?;
        while let Some(line) = pending.pop() {
            let entry = &self.lines[line];
            let node = GraphNode {
                line,
                depth: entry.depth as usize,
                collapsed: self.is_collapsed(line),
                expandable: entry.is_foldable(),
            };
            push(&mut graph.nodes, node)?;
            if node.collapsed {
                continue;
            }
            let first = graph.edges.len();
            for child in lines::children(&self.lines, line) {
                if remaining == 0 {
                    graph.truncated = true;
                    break;
                }
                remaining -= 1;
                let edge = GraphEdge {
                    from: line,
                    to: child,
                };
                push(&mut graph.edges, edge)?;
            }
            // Last first, so that the first child and all below it come next.
            for edge in graph.edges[first..].iter().rev() {
                push(&mut pending, edge.to)?;
            }
        }
        Ok(graph)
    }
}

impl FormattedDocument {
    /// The deepest level to open so that at most `budget` nodes are on view.
    ///
    /// For [`Folds::collapse_below_depth`], when a graph is truncated. When everything
    /// fits, this is one more than the deepest node's depth, which collapses nothing.
    /// Zero is also the answer when not even the root fits.
    ///
    /// Counts the nodes of every root, as the reference does. With several roots the
    /// answer can be shallower than one graph needs, and more rows can be on view.
    pub fn depth_that_fits(&self, budget: usize) -> Result<usize, CoreError> {
        let mut per_depth: Vec<usize> = Vec::new();
        for entry in self.lines.iter() {
            if entry.kind == LineKind::Closer {
                continue;
            }
            // Depth grows by one at a time.
            match per_depth.get_mut(entry.depth as usize) {
                Some(count) => *count += 1,
                None => push(&mut per_depth, 1)?,
            }
        }
        let mut total = 0;
        for (depth, count) in per_depth.iter().enumerate() {
            total += count;
            if total > budget {
                return Ok(depth.saturating_sub(1));
            }
        }
        Ok(per_depth.len())
    }
}
