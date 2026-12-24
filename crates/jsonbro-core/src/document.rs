use crate::nodes::{Names, Node, Nodes};
use crate::{CoordinateSpace, CoreError, JsString, NodeKind, Repair, Span};
use serde::{Deserialize, Serialize};

/// An opaque, document-local arena index. IDs are not stable across reparses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub(crate) usize);
impl NodeId {
    /// Construct a candidate index; `Document::node` validates its bounds.
    pub fn from_index(index: usize) -> Self {
        Self(index)
    }
    /// The local numeric index, useful for explicit transport adapters.
    pub fn index(self) -> usize {
        self.0
    }
}

/// An owned flat syntax arena; no recursive value/drop structure is required.
///
/// Nodes retain all object occurrences, including duplicate keys. Use
/// [`project_value`](crate::project_value) for later-wins own-property semantics.
/// The raw storage is private and is not a wire API.
#[derive(Debug, Clone)]
pub struct Document {
    pub(crate) source: JsString,
    /// Decoded text, only when escaped-document preparation replaced the source.
    pub(crate) prepared: Option<JsString>,
    pub(crate) nodes: Nodes,
    pub(crate) names: Names,
    pub(crate) roots: Vec<NodeId>,
    pub(crate) repairs: Vec<Repair>,
    pub(crate) line_starts: Vec<usize>,
}
impl Document {
    /// Original caller input, before optional escaped-document preparation.
    pub fn source(&self) -> &JsString {
        &self.source
    }
    /// Text addressed by node spans, repair offsets and line starts.
    pub fn coordinate_text(&self) -> &JsString {
        self.prepared.as_ref().unwrap_or(&self.source)
    }
    /// Whether parser coordinates address original or prepared text.
    pub fn coordinate_space(&self) -> CoordinateSpace {
        if self.prepared.is_some() {
            CoordinateSpace::Prepared
        } else {
            CoordinateSpace::Original
        }
    }
    /// Total syntax nodes, including duplicate occurrences and emitted extra roots.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
    /// The first emitted root, if present.
    pub fn root(&self) -> Option<NodeId> {
        self.roots.first().copied()
    }
    /// Every emitted root; reference formatting can observe more than one.
    pub fn roots(&self) -> &[NodeId] {
        &self.roots
    }
    /// Validate and borrow a node in this document's index space.
    pub fn node(&self, id: NodeId) -> Result<NodeRef<'_>, CoreError> {
        self.nodes
            .get(id)
            .map(|_| NodeRef { document: self, id })
            .ok_or(CoreError::InvalidNode(id.0))
    }
    /// Repair diagnostics in reference report order.
    pub fn repairs(&self) -> &[Repair] {
        &self.repairs
    }
    /// Keep only the repairs, for when the rest of the document is no longer needed.
    ///
    /// There can be millions, each with its own message, which makes copying them slow.
    ///
    /// ```
    /// # use jsonbro_core::{parse_string, ParseOptions};
    /// let document = parse_string("['a']".into(), &ParseOptions::default())?;
    /// assert_eq!(document.into_repairs().len(), 1);
    /// # Ok::<(), jsonbro_core::CoreError>(())
    /// ```
    pub fn into_repairs(self) -> Vec<Repair> {
        self.repairs
    }
    /// Whether any reported repair is structural.
    pub fn structurally_repaired(&self) -> bool {
        self.repairs.iter().any(|r| r.kind.is_structural())
    }
    /// Line starts scanned by the parser, not necessarily every line after early exit.
    pub fn line_starts(&self) -> &[usize] {
        &self.line_starts
    }
    /// The property name of a node.
    pub(crate) fn key(&self, node: &Node) -> Option<&JsString> {
        node.name().map(|name| &self.names[name])
    }
    /// Replay the parser's event order from the arena, without recursion.
    pub(crate) fn walk(&self) -> Walk<'_> {
        Walk {
            document: self,
            next: self.root().map(Step::Enter),
            root: 0,
        }
    }
}

/// One position in a depth-first walk. Only containers are left.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Step {
    Enter(NodeId),
    Leave(NodeId),
}
/// Depth-first traversal over every emitted root, in source order.
pub(crate) struct Walk<'a> {
    document: &'a Document,
    next: Option<Step>,
    root: usize,
}
impl Iterator for Walk<'_> {
    type Item = Step;
    fn next(&mut self) -> Option<Step> {
        let step = self.next?;
        let nodes = &self.document.nodes;
        self.next = match step {
            Step::Enter(id) if !matches!(nodes[id].kind, NodeKind::Scalar(_)) => {
                Some(nodes.first_child(id).map_or(Step::Leave(id), Step::Enter))
            }
            Step::Enter(id) | Step::Leave(id) => {
                match (nodes[id].next_sibling(), nodes[id].parent()) {
                    (Some(sibling), _) => Some(Step::Enter(sibling)),
                    (None, Some(parent)) => Some(Step::Leave(parent)),
                    (None, None) => {
                        self.root += 1;
                        self.document.roots.get(self.root).copied().map(Step::Enter)
                    }
                }
            }
        };
        Some(step)
    }
}
/// A validated node borrowing its owning document.
#[derive(Debug, Clone, Copy)]
pub struct NodeRef<'a> {
    document: &'a Document,
    id: NodeId,
}
impl<'a> NodeRef<'a> {
    fn raw(self) -> &'a Node {
        &self.document.nodes[self.id]
    }
    /// Local checked node ID.
    pub fn id(self) -> NodeId {
        self.id
    }
    /// Container or decoded scalar kind.
    pub fn kind(self) -> &'a NodeKind {
        &self.raw().kind
    }
    /// Object property name, absent on array elements/root.
    pub fn key(self) -> Option<&'a JsString> {
        self.document.key(self.raw())
    }
    /// Parent node ID.
    pub fn parent(self) -> Option<NodeId> {
        self.raw().parent()
    }
    /// First direct child, preserving occurrence order.
    pub fn first_child(self) -> Option<NodeId> {
        self.document.nodes.first_child(self.id)
    }
    /// Next sibling in this document.
    pub fn next_sibling(self) -> Option<NodeId> {
        self.raw().next_sibling()
    }
    /// Number of direct children.
    pub fn child_count(self) -> usize {
        self.raw().child_count()
    }
    /// Source interval, absent for synthesized values without a source occurrence.
    pub fn span(self) -> Option<Span> {
        self.raw().span(self.document.coordinate_space())
    }
}
