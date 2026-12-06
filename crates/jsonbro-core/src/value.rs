use crate::{JsString, NodeKind, PathSegmentKind};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ValueNode {
    pub kind: NodeKind,
    pub children: Vec<(Option<JsString>, usize)>,
}
/// An owned flat semantic JSON value with own-property object semantics.
///
/// Internal indices/storage are private. Objects contain unique own keys, and
/// arrays retain their order. Dropping deeply nested values does not recurse.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    pub(crate) nodes: Vec<ValueNode>,
    pub(crate) root: usize,
}
impl Value {
    /// Root container/scalar kind, if this value contains a root.
    pub fn root_kind(&self) -> Option<&NodeKind> {
        self.nodes.get(self.root).map(|n| &n.kind)
    }
    /// Number of semantic nodes owned by this value.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
    /// Number of direct children of the root.
    pub fn child_count(&self) -> usize {
        self.nodes.get(self.root).map_or(0, |n| n.children.len())
    }
}
/// A structural comparison change; unchanged values are omitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    /// A right-only value.
    Added,
    /// A left-only value.
    Removed,
    /// A changed value.
    Modified,
}
/// A comparison operation interpreted against the original document.
#[derive(Debug, Clone, PartialEq)]
pub struct DiffOperation {
    /// Change category.
    pub kind: DiffKind,
    /// String path segments; array modifications/removals use original indices.
    pub path: Vec<JsString>,
    /// Container kind for every path segment, eliminating numeric-key ambiguity.
    pub kinds: Vec<PathSegmentKind>,
    /// Original subtree when the operation contains one.
    pub old_value: Option<Value>,
    /// Target subtree when the operation contains one.
    pub new_value: Option<Value>,
    /// Array addition's insertion point in original coordinates.
    pub array_anchor: Option<usize>,
}
