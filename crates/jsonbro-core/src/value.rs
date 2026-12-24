use crate::bounds::push;
use crate::document::Node;
use crate::{CoreError, Document, JsString, NodeId, NodeKind, RepairKind, Scalar};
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
///
/// Two values are equal only if their properties are in the same order. To ignore the
/// order, [`compare`](crate::compare) them.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    /// The root comes first and children after their parent, always as [`lay_out`]
    /// places them, so values with the same content in the same order have equal storage.
    pub(crate) nodes: Vec<ValueNode>,
}
impl Value {
    /// The root value.
    pub fn root(&self) -> ValueRef<'_> {
        ValueRef {
            value: self,
            index: 0,
        }
    }
    /// Number of semantic nodes owned by this value.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
    /// A document holding this value, for formatting it and everything built on that.
    ///
    /// It has no source text, so its nodes have no span.
    pub fn to_document(&self) -> Result<Document, CoreError> {
        let mut nodes = Vec::new();
        for node in &self.nodes {
            push(
                &mut nodes,
                Node {
                    kind: node.kind.clone(),
                    key: None,
                    parent: None,
                    first_child: node.children.first().map(|(_, child)| NodeId(*child)),
                    next_sibling: None,
                    child_count: node.children.len(),
                    span: None,
                },
            )?;
        }
        for (parent, node) in self.nodes.iter().enumerate() {
            let mut following = node.children.iter().skip(1);
            for (key, child) in &node.children {
                let placed = &mut nodes[*child];
                placed.key.clone_from(key);
                placed.parent = Some(NodeId(parent));
                placed.next_sibling = following.next().map(|(_, next)| NodeId(*next));
            }
        }
        Ok(Document {
            source: JsString::default(),
            prepared: None,
            nodes,
            roots: vec![NodeId(0)],
            repairs: Vec::new(),
            line_starts: vec![0],
        })
    }
}
/// A borrowed position inside a [`Value`].
#[derive(Debug, Clone, Copy)]
pub struct ValueRef<'a> {
    value: &'a Value,
    index: usize,
}
impl<'a> ValueRef<'a> {
    pub(crate) fn at(value: &'a Value, index: usize) -> Self {
        Self { value, index }
    }
    /// Copy this part as a value of its own.
    pub fn to_value(self) -> Result<Value, CoreError> {
        lay_out(self.index, |index| {
            let node = &self.value.nodes[index];
            Ok((node.kind.clone(), node.children.clone()))
        })
    }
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
    // Every parsed document has a root; the parser synthesises null otherwise.
    let root = document.root().ok_or(CoreError::InvalidNode(0))?;
    lay_out(root, |id| {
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
        Ok((document.nodes[id.0].kind.clone(), children))
    })
}
/// Build a value from its root, asking for the kind and children of each node.
///
/// Children need only be in insertion order: array-index names are moved to the front.
pub(crate) fn lay_out<T>(
    root: T,
    mut open: impl FnMut(T) -> Result<(NodeKind, Vec<(Option<JsString>, T)>), CoreError>,
) -> Result<Value, CoreError> {
    let reserved = || ValueNode {
        kind: NodeKind::Scalar(Scalar::Null),
        children: Vec::new(),
    };
    let mut nodes = Vec::new();
    let mut pending = Vec::new();
    push(&mut nodes, reserved())?;
    push(&mut pending, (root, 0))?;
    while let Some((item, index)) = pending.pop() {
        let (kind, mut children) = open(item)?;
        if kind == NodeKind::Object {
            // Stable: keys that are not array indices keep insertion order.
            children.sort_by_key(|(key, _)| {
                key.as_ref()
                    .and_then(array_index)
                    .map_or((true, 0), |n| (false, n))
            });
        }
        let mut placed = Vec::new();
        placed
            .try_reserve_exact(children.len())
            .map_err(|_| CoreError::Allocation)?;
        for (key, child) in children {
            placed.push((key, nodes.len()));
            push(&mut pending, (child, nodes.len()))?;
            push(&mut nodes, reserved())?;
        }
        nodes[index] = ValueNode {
            kind,
            children: placed,
        };
    }
    Ok(Value { nodes })
}
/// The ECMAScript array index a key spells canonically, if it does.
pub(crate) fn array_index(key: &JsString) -> Option<u32> {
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
