//! Structural comparison of two values.

use crate::align::{align, Classes, Side, Step};
use crate::bounds::{check_count, copy_units, push};
use crate::{CoreError, DiffOptions, JsString, NodeKind, Resource, Value, ValueRef};
use std::collections::HashMap;
use std::sync::Arc;

/// One step from a container to something inside it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PathSegment {
    /// A property of an object, whatever its name looks like. Shared, because every
    /// change inside a container repeats the container's name.
    Key(Arc<JsString>),
    /// A zero-based position in an array.
    Index(usize),
}
impl PathSegment {
    /// The segment as text, for [`format_path`](crate::format_path) and
    /// [`line_for_path`](crate::FormattedDocument::line_for_path).
    pub fn to_js_string(&self) -> JsString {
        match self {
            Self::Key(name) => JsString::clone(name),
            Self::Index(index) => JsString::from(index.to_string()),
        }
    }
}

impl From<&str> for PathSegment {
    fn from(name: &str) -> Self {
        Self::Key(Arc::new(name.into()))
    }
}
impl From<JsString> for PathSegment {
    fn from(name: JsString) -> Self {
        Self::Key(Arc::new(name))
    }
}
impl From<usize> for PathSegment {
    fn from(index: usize) -> Self {
        Self::Index(index)
    }
}

/// What changed at a path.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Only the new document has a value here.
    Added {
        /// The new value.
        value: Value,
        /// For an array element, the position in the old array it belongs before.
        /// Absent for a property.
        anchor: Option<usize>,
    },
    /// Only the old document has a value here.
    Removed {
        /// The old value.
        old: Value,
    },
    /// Both have a value here, and one replaces the other whole.
    Modified {
        /// The old value.
        old: Value,
        /// The new value.
        new: Value,
    },
}

/// One difference, expressed against the old document.
///
/// Positions in `path` are those of the old arrays, except the last position of an
/// added element, which is its place in the new array. So any selection of changes can
/// be [applied](crate::apply) without one shifting another.
#[derive(Debug, Clone, PartialEq)]
pub struct DiffOperation {
    /// Where the change is. Empty when the whole document was replaced.
    pub path: Vec<PathSegment>,
    /// What changed.
    pub change: Change,
}

/// Pending work. Sides are node indices, absent where there is no value.
struct Frame<'a> {
    /// Path length of the container.
    depth: usize,
    segment: Option<Segment<'a>>,
    old: Option<usize>,
    new: Option<usize>,
    anchor: Option<usize>,
}
#[derive(Clone, Copy)]
enum Segment<'a> {
    Key(&'a JsString),
    Index(usize),
}

/// List the differences between two values, in document order.
///
/// Property order never counts as a change, and `-0` equals `0`. Arrays of records
/// with a unique `id`, `_id`, `uuid`, `key` or `name` are matched by it, so moving a
/// record is not a change either. Other arrays are matched by content, up to
/// [`DiffOptions::array_align_budget`], and by position beyond it.
pub fn compare(
    old: &Value,
    new: &Value,
    options: &DiffOptions,
) -> Result<Vec<DiffOperation>, CoreError> {
    let mut classes = Classes::default();
    let (old_classes, new_classes) = (classes.of(old)?, classes.of(new)?);
    drop(classes);
    let comparison = Comparison {
        old: Side {
            value: old,
            classes: &old_classes,
        },
        new: Side {
            value: new,
            classes: &new_classes,
        },
        options,
    };
    let mut operations = Vec::new();
    let mut segments = 0usize;
    let mut path: Vec<(Segment<'_>, Option<PathSegment>)> = Vec::new();
    let mut stack = Vec::new();
    let root = Frame {
        depth: 0,
        segment: None,
        old: Some(0),
        new: Some(0),
        anchor: None,
    };
    push(&mut stack, root)?;
    while let Some(frame) = stack.pop() {
        // Whatever was compared since the container was entered lay deeper.
        path.truncate(frame.depth);
        if let Some(segment) = frame.segment {
            push(&mut path, (segment, None))?;
        }
        let Some(change) = comparison.step(&frame, path.len(), &mut stack)? else {
            continue;
        };
        segments = segments.saturating_add(path.len());
        check_count(Resource::Work, options.max_path_segments, Some(segments))?;
        let mut owned = Vec::new();
        owned
            .try_reserve_exact(path.len())
            .map_err(|_| CoreError::Allocation)?;
        for (segment, shared) in &mut path {
            // Copied for the first change below a container, then shared by the rest.
            let segment = match (&*shared, *segment) {
                (Some(copied), _) => PathSegment::clone(copied),
                (None, Segment::Key(name)) => copy_units(name.units())?.into(),
                (None, Segment::Index(index)) => index.into(),
            };
            push(&mut owned, shared.insert(segment).clone())?;
        }
        let path = owned;
        push(&mut operations, DiffOperation { path, change })?;
    }
    Ok(operations)
}

struct Comparison<'a> {
    old: Side<'a>,
    new: Side<'a>,
    options: &'a DiffOptions,
}
impl<'a> Comparison<'a> {
    /// Report a change, or queue what a container holds, or neither if both are equal.
    fn step(
        &self,
        frame: &Frame<'a>,
        depth: usize,
        stack: &mut Vec<Frame<'a>>,
    ) -> Result<Option<Change>, CoreError> {
        let copy = |side: Side<'_>, index| ValueRef::at(side.value, index).to_value();
        let (old, new) = match (frame.old, frame.new) {
            (Some(old), Some(new)) => (old, new),
            (Some(old), None) => {
                let old = copy(self.old, old)?;
                return Ok(Some(Change::Removed { old }));
            }
            (None, Some(new)) => {
                let (value, anchor) = (copy(self.new, new)?, frame.anchor);
                return Ok(Some(Change::Added { value, anchor }));
            }
            (None, None) => return Ok(None),
        };
        if self.equal(old, new) {
            return Ok(None);
        }
        let first = stack.len();
        match (
            &self.old.value.nodes[old].kind,
            &self.new.value.nodes[new].kind,
        ) {
            (NodeKind::Object, NodeKind::Object) => self.object(old, new, depth, stack)?,
            (NodeKind::Array, NodeKind::Array) => self.array(old, new, depth, stack)?,
            _ => {
                let (old, new) = (copy(self.old, old)?, copy(self.new, new)?);
                return Ok(Some(Change::Modified { old, new }));
            }
        }
        // Popping then takes them in document order.
        stack[first..].reverse();
        Ok(None)
    }

    fn equal(&self, old: usize, new: usize) -> bool {
        self.old.classes[old] == self.new.classes[new]
    }

    fn object(
        &self,
        old: usize,
        new: usize,
        depth: usize,
        stack: &mut Vec<Frame<'a>>,
    ) -> Result<(), CoreError> {
        let (old, new) = (&self.old.value.nodes[old], &self.new.value.nodes[new]);
        let mut only_new = HashMap::new();
        only_new
            .try_reserve(new.children.len())
            .map_err(|_| CoreError::Allocation)?;
        only_new.extend(new.children.iter().map(|(key, child)| (key, *child)));
        let frame = |key: &'a Option<JsString>, old, new| Frame {
            depth,
            segment: key.as_ref().map(Segment::Key),
            old,
            new,
            anchor: None,
        };
        for (key, child) in &old.children {
            let other = only_new.remove(key);
            if !other.is_some_and(|other| self.equal(*child, other)) {
                push(stack, frame(key, Some(*child), other))?;
            }
        }
        if !self.options.strict {
            for (key, child) in &new.children {
                if only_new.contains_key(key) {
                    push(stack, frame(key, None, Some(*child)))?;
                }
            }
        }
        Ok(())
    }

    fn array(
        &self,
        old: usize,
        new: usize,
        depth: usize,
        stack: &mut Vec<Frame<'a>>,
    ) -> Result<(), CoreError> {
        let budget = self.options.array_align_budget;
        let steps = align(self.old, old, self.new, new, budget)?;
        let old_child = |index: usize| self.old.value.nodes[old].children[index].1;
        let new_child = |index: usize| self.new.value.nodes[new].children[index].1;
        let frame = |index, old, new, anchor| Frame {
            depth,
            segment: Some(Segment::Index(index)),
            old,
            new,
            anchor,
        };
        for step in steps {
            let next = match step {
                Step::Pair { old, new } => {
                    let (before, after) = (old_child(old), new_child(new));
                    if self.equal(before, after) {
                        continue;
                    }
                    frame(old, Some(before), Some(after), None)
                }
                Step::Remove { old } => frame(old, Some(old_child(old)), None, None),
                Step::Add { .. } if self.options.strict => continue,
                Step::Add { new, anchor } => frame(new, None, Some(new_child(new)), Some(anchor)),
            };
            push(stack, next)?;
        }
        Ok(())
    }
}
