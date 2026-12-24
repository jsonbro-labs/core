use crate::bounds::push;
use crate::{CoreError, Document, JsString, NodeId, NodeKind, PathSegmentKind, RepairKind};
use std::collections::HashMap;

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
    /// The root value.
    pub fn root(&self) -> ValueRef<'_> {
        ValueRef {
            value: self,
            index: self.root,
        }
    }
    /// Number of semantic nodes owned by this value.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}
/// A borrowed position inside a [`Value`].
#[derive(Debug, Clone, Copy)]
pub struct ValueRef<'a> {
    value: &'a Value,
    index: usize,
}
impl<'a> ValueRef<'a> {
    /// Container or decoded scalar kind.
    pub fn kind(self) -> &'a NodeKind {
        &self.value.nodes[self.index].kind
    }
    /// Direct children in JavaScript own-key order; array elements have no key.
    pub fn children(
        self,
    ) -> impl ExactSizeIterator<Item = (Option<&'a JsString>, ValueRef<'a>)> + 'a {
        let value = self.value;
        value.nodes[self.index]
            .children
            .iter()
            .map(move |(key, index)| {
                let index = *index;
                (key.as_ref(), ValueRef { value, index })
            })
    }
}

/// Project a document's first root to its semantic value.
///
/// A duplicate key keeps its first position and its last value. Array-index keys
/// come first in ascending order, as JavaScript enumerates them. Every key,
/// including `__proto__`, is ordinary own data (approved deviation E-001).
pub fn project_value(document: &Document) -> Result<Value, CoreError> {
    let duplicates = document
        .repairs
        .iter()
        .any(|r| r.kind == RepairKind::DuplicateKey);
    let mut nodes: Vec<ValueNode> = Vec::new();
    let mut pending = Vec::new();
    // Every parsed document has a root; the parser synthesises null otherwise.
    let root = document.root().ok_or(CoreError::InvalidNode(0))?;
    push(&mut nodes, value_node(document, root))?;
    push(&mut pending, (root, 0))?;
    while let Some((id, index)) = pending.pop() {
        let mut children: Vec<(Option<JsString>, NodeId)> = Vec::new();
        let mut slots: HashMap<&JsString, usize> = HashMap::new();
        let mut next = document.nodes[id.0].first_child;
        while let Some(child) = next {
            let node = &document.nodes[child.0];
            next = node.next_sibling;
            if let (true, Some(key)) = (duplicates, &node.key) {
                if let Some(&slot) = slots.get(key) {
                    children[slot].1 = child;
                    continue;
                }
                slots.insert(key, children.len());
            }
            push(&mut children, (node.key.clone(), child))?;
        }
        if document.nodes[id.0].kind == NodeKind::Object {
            // Stable: keys that are not array indices keep insertion order.
            children.sort_by_key(|(key, _)| {
                key.as_ref()
                    .and_then(array_index)
                    .map_or((true, 0), |n| (false, n))
            });
        }
        let mut projected = Vec::new();
        for (key, child) in children {
            push(&mut projected, (key, nodes.len()))?;
            push(&mut pending, (child, nodes.len()))?;
            push(&mut nodes, value_node(document, child))?;
        }
        nodes[index].children = projected;
    }
    Ok(Value { nodes, root: 0 })
}
fn value_node(document: &Document, id: NodeId) -> ValueNode {
    ValueNode {
        kind: document.nodes[id.0].kind.clone(),
        children: Vec::new(),
    }
}
/// The ECMAScript array index a key spells canonically, if it does.
fn array_index(key: &JsString) -> Option<u32> {
    let units = key.units();
    if units.is_empty() || units.len() > 10 || (units[0] == 48 && units.len() > 1) {
        return None;
    }
    let mut value = 0u64;
    for &unit in units {
        if !(48..=57).contains(&unit) {
            return None;
        }
        value = value * 10 + u64::from(unit - 48);
    }
    u32::try_from(value).ok().filter(|&n| n != u32::MAX)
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
