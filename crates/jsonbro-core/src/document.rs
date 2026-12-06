use crate::{CoordinateSpace, CoreError, JsString, NodeKind, ParseEvent, Repair, Span, Token};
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

#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub kind: NodeKind,
    pub key: Option<JsString>,
    pub parent: Option<NodeId>,
    pub first_child: Option<NodeId>,
    pub next_sibling: Option<NodeId>,
    pub child_count: usize,
    pub span: Option<Span>,
}

/// An owned flat syntax arena; no recursive value/drop structure is required.
///
/// Nodes retain all object occurrences. Semantic projection will apply later-wins
/// own-property rules separately. Its raw storage is private and is not a wire API.
#[derive(Debug, Clone)]
pub struct Document {
    pub(crate) source: JsString,
    pub(crate) prepared: JsString,
    pub(crate) space: CoordinateSpace,
    pub(crate) nodes: Vec<Node>,
    pub(crate) roots: Vec<NodeId>,
    pub(crate) events: Vec<ParseEvent>,
    pub(crate) tokens: Vec<Token>,
    pub(crate) repairs: Vec<Repair>,
    pub(crate) line_starts: Vec<usize>,
}
impl Document {
    /// Original caller input, before optional escaped-document preparation.
    pub fn source(&self) -> &JsString {
        &self.source
    }
    /// Text addressed by parser token/repair coordinates.
    pub fn coordinate_text(&self) -> &JsString {
        &self.prepared
    }
    /// Whether parser coordinates address original or prepared text.
    pub fn coordinate_space(&self) -> CoordinateSpace {
        self.space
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
            .get(id.0)
            .map(|_| NodeRef { document: self, id })
            .ok_or(CoreError::InvalidNode(id.0))
    }
    /// Scanner evidence in read order.
    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }
    /// Repair diagnostics in reference report order.
    pub fn repairs(&self) -> &[Repair] {
        &self.repairs
    }
    /// Whether any reported repair is structural.
    pub fn structurally_repaired(&self) -> bool {
        self.repairs.iter().any(|r| r.kind.is_structural())
    }
    /// Ordered parse events used by the pretty/compact projections.
    pub fn events(&self) -> &[ParseEvent] {
        &self.events
    }
    /// Line starts scanned by the parser, not necessarily every line after early exit.
    pub fn line_starts(&self) -> &[usize] {
        &self.line_starts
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
        &self.document.nodes[self.id.0]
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
        self.raw().key.as_ref()
    }
    /// Parent node ID.
    pub fn parent(self) -> Option<NodeId> {
        self.raw().parent
    }
    /// First direct child, preserving occurrence order.
    pub fn first_child(self) -> Option<NodeId> {
        self.raw().first_child
    }
    /// Next sibling in this document.
    pub fn next_sibling(self) -> Option<NodeId> {
        self.raw().next_sibling
    }
    /// Number of direct children.
    pub fn child_count(self) -> usize {
        self.raw().child_count
    }
    /// Source interval, absent for synthesized values without a source occurrence.
    pub fn span(self) -> Option<Span> {
        self.raw().span
    }
}
