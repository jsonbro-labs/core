//! Applying selected changes to the document they were found in.

use crate::bounds::push;
use crate::value::{array_index, lay_out, ValueNode};
use crate::{Change, CoreError, DiffOperation, JsString, NodeKind, PathSegment, Scalar, Value};
use std::collections::HashMap;

/// Apply changes to the value they were computed against, giving a new value.
///
/// Any selection of what [`compare`](crate::compare) returned can be applied, as in
/// `apply(&old, changes.iter().filter(..))`. Every path is read against `original`,
/// never against the outcome of another change. Keep the order `compare` gave:
/// elements added at the same place are inserted in the order they come.
///
/// Applying every change need not reproduce the new document exactly. Records matched
/// by identity keep their old order, and new ones go last.
///
/// Changes made by hand are accepted too, and mostly read as in the reference. Where a
/// container on the way is missing or null, even for a removal, it is created. An anchor
/// past the end means the end. Removing something missing, or going through a scalar
/// inside the document, does nothing more.
///
/// [`CoreError::InvalidPatch`] is for what has no sensible result: a path into a document
/// that is itself a scalar, setting or going through a property name in an array unless it
/// spells a position, a position that would leave a gap, and removing the whole document.
///
/// ```
/// use jsonbro_core::{
///     apply, compare, minify, parse, project_value, DiffOptions, ParseOptions, Value,
/// };
///
/// let read = |text| project_value(&parse(text, &ParseOptions::default())?);
/// let old = read(r#"{"a": 1, "b": [1, 2]}"#)?;
/// let new = read(r#"{"a": 2, "b": [1, 2, 3]}"#)?;
/// let changes = compare(&old, &new, &DiffOptions::default())?;
/// assert_eq!(changes.len(), 2);
///
/// // Take only the second change.
/// let merged: Value = apply(&old, &changes[1..])?;
/// let text = minify(&merged.to_document()?, 100)?;
/// assert_eq!(text.to_utf8()?, r#"{"a":1,"b":[1,2,3]}"#);
/// # Ok::<(), jsonbro_core::CoreError>(())
/// ```
pub fn apply<'a>(
    original: &Value,
    operations: impl IntoIterator<Item = &'a DiffOperation>,
) -> Result<Value, CoreError> {
    let mut all = Vec::new();
    for operation in operations {
        push(&mut all, operation)?;
    }
    // Replacing the whole document leaves nothing for other changes to do.
    if let Some(whole) = all.iter().find(|operation| operation.path.is_empty()) {
        return match &whole.change {
            Change::Added { value, .. } | Change::Modified { new: value, .. } => {
                value.root().to_value()
            }
            Change::Removed { .. } => Err(invalid("a document cannot be removed from itself")),
        };
    }
    let mut draft = Draft::new(original)?;
    let mut structural = Vec::new();
    // Values first, while every array still has its original positions.
    for operation in all {
        if draft.restructures(operation)? {
            push(&mut structural, operation)?;
        } else {
            draft.change_value(operation)?;
        }
    }
    // Then each array at once. All are found before any of them changes, so it does
    // not matter which goes first, even when one contains another.
    let mut arrays: HashMap<usize, Vec<&DiffOperation>> = HashMap::new();
    for operation in structural {
        let parent = &operation.path[..operation.path.len() - 1];
        if let Some(array) = draft.array_at(parent)? {
            push(arrays.entry(array).or_default(), operation)?;
        }
    }
    for (array, operations) in arrays {
        draft.rebuild(array, &operations)?;
    }
    draft.finish()
}

fn invalid(reason: &str) -> CoreError {
    CoreError::InvalidPatch(reason.into())
}

/// Stands for a removed property, so that later ones keep their place.
const REMOVED: usize = usize::MAX;

/// A value being edited. New nodes are appended; replaced ones are left behind.
struct Draft {
    nodes: Vec<ValueNode>,
    /// Where each property is, for the objects a path went through.
    names: HashMap<usize, HashMap<JsString, usize>>,
    /// The way last taken from the root: each segment and the node it led to. Changes
    /// come in document order, so most of it serves the next one too. It stays valid
    /// because a change only touches what is below the way it took.
    trail: Vec<(PathSegment, usize)>,
}
impl Draft {
    fn new(original: &Value) -> Result<Self, CoreError> {
        let mut draft = Self {
            nodes: Vec::new(),
            names: HashMap::new(),
            trail: Vec::new(),
        };
        draft.graft(original)?;
        for node in &mut draft.nodes {
            // The reference copies through JSON text, which has no negative zero.
            if let NodeKind::Scalar(Scalar::Number(value)) = &mut node.kind {
                *value += 0.0;
            }
        }
        Ok(draft)
    }

    /// Append a copy of a value. Returns its root.
    fn graft(&mut self, value: &Value) -> Result<usize, CoreError> {
        let base = self.nodes.len();
        self.nodes
            .try_reserve(value.nodes.len())
            .map_err(|_| CoreError::Allocation)?;
        self.nodes.extend(value.nodes.iter().map(|node| {
            let mut node = node.clone();
            for (_, child) in &mut node.children {
                *child += base;
            }
            node
        }));
        Ok(base)
    }

    /// Where an object's property is among its children.
    fn names(&mut self, object: usize) -> &mut HashMap<JsString, usize> {
        let children = &self.nodes[object].children;
        self.names.entry(object).or_insert_with(|| {
            let named = children.iter().enumerate();
            named
                .filter_map(|(slot, (key, _))| Some((key.clone()?, slot)))
                .collect()
        })
    }

    /// The child a segment leads to. The container decides how it is read.
    fn child(&mut self, container: usize, segment: &PathSegment) -> Option<usize> {
        let slot = match self.nodes[container].kind {
            NodeKind::Object => match segment {
                PathSegment::Key(name) => self.names(container).get(&**name).copied(),
                PathSegment::Index(_) => {
                    let name = segment.to_js_string();
                    self.names(container).get(&name).copied()
                }
            },
            NodeKind::Array => position(segment),
            NodeKind::Scalar(_) => None,
        }?;
        let child = self.nodes[container].children.get(slot)?;
        Some(child.1)
    }

    fn set(
        &mut self,
        container: usize,
        segment: &PathSegment,
        node: usize,
    ) -> Result<(), CoreError> {
        if self.nodes[container].kind == NodeKind::Object {
            let name = segment.to_js_string();
            let end = self.nodes[container].children.len();
            let slot = *self.names(container).entry(name.clone()).or_insert(end);
            return match self.nodes[container].children.get_mut(slot) {
                Some(child) => {
                    child.1 = node;
                    Ok(())
                }
                None => push(&mut self.nodes[container].children, (Some(name), node)),
            };
        }
        let elements = &mut self.nodes[container].children;
        match position(segment) {
            Some(index) if index < elements.len() => {
                elements[index].1 = node;
                Ok(())
            }
            Some(index) if index == elements.len() => push(elements, (None, node)),
            Some(_) => Err(invalid("a position past the end of an array")),
            None => Err(invalid("a property name in an array")),
        }
    }

    fn remove(&mut self, container: usize, segment: &PathSegment) {
        if self.nodes[container].kind == NodeKind::Object {
            let slot = self.names(container).remove(&segment.to_js_string());
            if let Some(slot) = slot {
                self.nodes[container].children[slot].1 = REMOVED;
            }
        } else if let Some(index) = position(segment) {
            let elements = &mut self.nodes[container].children;
            if index < elements.len() {
                elements.remove(index);
            }
        }
    }

    /// Take a path as far as it goes. Whether that was all the way.
    fn follow(&mut self, path: &[PathSegment]) -> Result<bool, CoreError> {
        let taken = self.trail.iter().zip(path);
        let shared = taken.take_while(|((segment, _), next)| segment == *next);
        let shared = shared.count();
        self.trail.truncate(shared);
        for segment in &path[shared..] {
            let Some(child) = self.child(self.here(), segment) else {
                return Ok(false);
            };
            push(&mut self.trail, (segment.clone(), child))?;
        }
        Ok(true)
    }
    /// Where the trail ends.
    fn here(&self) -> usize {
        self.trail.last().map_or(0, |&(_, node)| node)
    }

    /// The array at a path, if there is one.
    fn array_at(&mut self, path: &[PathSegment]) -> Result<Option<usize>, CoreError> {
        let found = self.follow(path)? && self.nodes[self.here()].kind == NodeKind::Array;
        Ok(found.then(|| self.here()))
    }

    /// Whether an operation inserts into or deletes from an array.
    fn restructures(&mut self, operation: &DiffOperation) -> Result<bool, CoreError> {
        let Some((PathSegment::Index(_), parent)) = operation.path.split_last() else {
            return Ok(false);
        };
        let replaces = matches!(operation.change, Change::Modified { .. });
        Ok(!replaces && self.array_at(parent)?.is_some())
    }

    /// Set or delete the value at a path, creating containers on the way.
    fn change_value(&mut self, operation: &DiffOperation) -> Result<(), CoreError> {
        let path = &operation.path;
        let Some((last, parent)) = path.split_last() else {
            return Ok(());
        };
        self.follow(parent)?;
        loop {
            let found = self.trail.len() == parent.len();
            match self.nodes[self.here()].kind {
                NodeKind::Object | NodeKind::Array if found => break,
                NodeKind::Object | NodeKind::Array => {}
                NodeKind::Scalar(_) if self.trail.is_empty() => {
                    return Err(invalid("a path into a document that is a scalar"));
                }
                // Replaced, as if nothing were there.
                NodeKind::Scalar(Scalar::Null) => drop(self.trail.pop()),
                NodeKind::Scalar(_) => return Ok(()),
            }
            let missing = self.trail.len();
            let kind = match path[missing + 1] {
                PathSegment::Index(_) => NodeKind::Array,
                PathSegment::Key(_) => NodeKind::Object,
            };
            let created = self.nodes.len();
            let children = Vec::new();
            push(&mut self.nodes, ValueNode { kind, children })?;
            self.set(self.here(), &path[missing], created)?;
            push(&mut self.trail, (path[missing].clone(), created))?;
        }
        let container = self.here();
        match &operation.change {
            Change::Added { value, .. } | Change::Modified { new: value, .. } => {
                let node = self.graft(value)?;
                self.set(container, last, node)
            }
            Change::Removed { .. } => {
                self.remove(container, last);
                Ok(())
            }
        }
    }

    /// Insert and delete elements, all at their original positions.
    fn rebuild(&mut self, array: usize, operations: &[&DiffOperation]) -> Result<(), CoreError> {
        let length = self.nodes[array].children.len();
        let mut added = Vec::new();
        let mut removed = Vec::new();
        for operation in operations {
            let Some(PathSegment::Index(index)) = operation.path.last() else {
                continue;
            };
            match &operation.change {
                Change::Added { value, anchor } => {
                    let node = self.graft(value)?;
                    push(&mut added, (anchor.unwrap_or(*index).min(length), node))?;
                }
                _ => push(&mut removed, *index)?,
            }
        }
        // Stable: elements added at one place keep the order they came in.
        added.sort_by_key(|&(anchor, _)| anchor);
        removed.sort_unstable();
        let mut added = added.into_iter().peekable();
        let mut removed = removed.into_iter().peekable();
        let mut elements = Vec::new();
        for (index, element) in std::mem::take(&mut self.nodes[array].children)
            .into_iter()
            .map(Some)
            .chain([None])
            .enumerate()
        {
            while let Some((_, node)) = added.next_if(|&(anchor, _)| anchor == index) {
                push(&mut elements, (None, node))?;
            }
            let mut keep = true;
            while removed.next_if_eq(&index).is_some() {
                keep = false;
            }
            if let (Some(element), true) = (element, keep) {
                push(&mut elements, element)?;
            }
        }
        self.nodes[array].children = elements;
        Ok(())
    }

    fn finish(mut self) -> Result<Value, CoreError> {
        lay_out(0, |index| {
            let node = &mut self.nodes[index];
            let mut children = std::mem::take(&mut node.children);
            children.retain(|&(_, child)| child != REMOVED);
            let kind = std::mem::replace(&mut node.kind, NodeKind::Scalar(Scalar::Null));
            Ok((kind, children))
        })
    }
}

/// The array position a segment names.
fn position(segment: &PathSegment) -> Option<usize> {
    match segment {
        PathSegment::Index(index) => Some(*index),
        PathSegment::Key(name) => array_index(name).map(|index| index as usize),
    }
}
