//! Compact storage for syntax nodes and their property names.
//!
//! A document has millions of nodes, so what one takes decides how large a document can
//! be opened, above all in WebAssembly, where memory ends at 4 GB and is never returned.
//! Indices take 32 bits, names are stored once, and nodes live in blocks, because growing
//! one long list needs room for two of them.

use crate::bounds::{check_limit, push};
use crate::{CoordinateSpace, CoreError, JsString, NodeId, NodeKind, Resource, Scalar, Span};
use std::borrow::Cow;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::ops::{Index, IndexMut};

/// Longest text a node can point into. The largest index stands for none.
pub(crate) const MAX_UNITS: usize = u32::MAX as usize - 1;

/// Nodes in a block. A document with fewer has one that grows as usual.
const BLOCK: usize = 1 << 12;

/// Names this few are compared one by one. A power of two.
const SCANNED_NAMES: usize = 16;

/// An index that may be absent, in 32 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Link(u32);
impl Link {
    const NONE: Self = Self(u32::MAX);
    /// Indices are checked against [`MAX_UNITS`] before they get here.
    fn to(index: usize) -> Self {
        Self(index as u32)
    }
    fn get(self) -> Option<usize> {
        (self != Self::NONE).then_some(self.0 as usize)
    }
}

/// A distinct property name of one document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct NameId(u32);

#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub kind: NodeKind,
    name: Link,
    parent: Link,
    next_sibling: Link,
    child_count: u32,
    start: Link,
    end: u32,
}
impl Node {
    pub(crate) fn parent(&self) -> Option<NodeId> {
        self.parent.get().map(NodeId)
    }
    pub(crate) fn next_sibling(&self) -> Option<NodeId> {
        self.next_sibling.get().map(NodeId)
    }
    pub(crate) fn child_count(&self) -> usize {
        self.child_count as usize
    }
    pub(crate) fn name(&self) -> Option<NameId> {
        self.name.get().map(|name| NameId(name as u32))
    }
    pub(crate) fn span(&self, space: CoordinateSpace) -> Option<Span> {
        self.start.get().map(|start| Span {
            start,
            end: self.end as usize,
            space,
        })
    }
    /// Move the end of a node that has a source interval.
    pub(crate) fn close(&mut self, end: usize) {
        self.end = end as u32;
    }
}

/// Where a new node goes.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub parent: NodeId,
    /// The parent's last child so far.
    pub previous: Option<NodeId>,
    pub name: Option<NameId>,
    /// Open containers, the parent included.
    pub depth: usize,
}

/// Roughly what the formatted document will take. The sums saturate: depths alone can
/// pass 32 bits.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Outline {
    pub lines: usize,
    /// The depths of all lines, added up.
    pub depths: usize,
    /// Units of brackets and scalars, as the source spells them.
    pub values: usize,
}

/// The nodes of a document, each container immediately followed by its first child.
#[derive(Debug, Clone, Default)]
pub(crate) struct Nodes {
    /// Full blocks, and the one being filled. Small documents need only the latter.
    full: Vec<Vec<Node>>,
    last: Vec<Node>,
    outline: Outline,
}
impl Nodes {
    pub(crate) fn len(&self) -> usize {
        self.full.len() * BLOCK + self.last.len()
    }
    pub(crate) fn get(&self, id: NodeId) -> Option<&Node> {
        let block = self.full.get(id.0 / BLOCK);
        if block.is_none() && id.0 / BLOCK > self.full.len() {
            return None;
        }
        block.unwrap_or(&self.last).get(id.0 % BLOCK)
    }
    pub(crate) fn first_child(&self, id: NodeId) -> Option<NodeId> {
        (self[id].child_count > 0).then_some(NodeId(id.0 + 1))
    }
    pub(crate) fn outline(&self) -> Outline {
        self.outline
    }
    /// Append a node. A container's first child must come right after it.
    pub(crate) fn add(
        &mut self,
        kind: NodeKind,
        place: Option<Place>,
        span: Option<(usize, usize)>,
    ) -> Result<NodeId, CoreError> {
        let id = NodeId(self.len());
        check_limit(Resource::Nodes, MAX_UNITS, id.0 + 1)?;
        let units = match (span, &kind) {
            (Some((start, end)), _) => end - start,
            (None, NodeKind::Scalar(Scalar::String(value))) => value.len() + 2,
            (None, NodeKind::Scalar(Scalar::LongNumber(value))) => value.as_str().len(),
            (None, _) => 5,
        };
        self.push(Node {
            kind,
            name: Link(
                place
                    .and_then(|place| place.name)
                    .map_or(u32::MAX, |name| name.0),
            ),
            parent: place.map_or(Link::NONE, |place| Link::to(place.parent.0)),
            next_sibling: Link::NONE,
            child_count: 0,
            start: span.map_or(Link::NONE, |(start, _)| Link::to(start)),
            end: span.map_or(0, |(_, end)| end as u32),
        })?;
        let outline = &mut self.outline;
        outline.values = outline.values.saturating_add(units);
        outline.lines = outline.lines.saturating_add(1);
        if let Some(place) = place {
            outline.depths = outline.depths.saturating_add(place.depth);
            if place.previous.is_none() {
                // The parent's closing bracket gets a line of its own.
                outline.lines = outline.lines.saturating_add(1);
                outline.depths = outline.depths.saturating_add(place.depth - 1);
            }
            self[place.parent].child_count += 1;
            if let Some(previous) = place.previous {
                self[previous].next_sibling = Link::to(id.0);
            } else {
                debug_assert_eq!(id.0, place.parent.0 + 1);
            }
        }
        Ok(id)
    }
    fn push(&mut self, node: Node) -> Result<(), CoreError> {
        if self.last.len() == BLOCK {
            let mut block = Vec::new();
            block
                .try_reserve_exact(BLOCK)
                .map_err(|_| CoreError::Allocation)?;
            push(&mut self.full, std::mem::replace(&mut self.last, block))?;
        }
        push(&mut self.last, node)
    }
}
impl Index<NodeId> for Nodes {
    type Output = Node;
    fn index(&self, id: NodeId) -> &Node {
        &self.full.get(id.0 / BLOCK).unwrap_or(&self.last)[id.0 % BLOCK]
    }
}
impl IndexMut<NodeId> for Nodes {
    fn index_mut(&mut self, id: NodeId) -> &mut Node {
        let block = self.full.get_mut(id.0 / BLOCK);
        &mut block.unwrap_or(&mut self.last)[id.0 % BLOCK]
    }
}

#[derive(Debug, Clone)]
struct Name {
    text: JsString,
    /// The name that last came after this one. Records repeat theirs in order, so it is
    /// nearly always the next one too, and saves looking it up.
    after: NameId,
    /// The container this was last seen in. It may be closed by now, which does no harm:
    /// no later container has the same id.
    seen_in: Link,
}

/// The distinct property names of a document.
#[derive(Debug, Clone, Default)]
pub(crate) struct Names {
    list: Vec<Name>,
    /// Units of all occurrences, with quotes, a colon and a space. Saturates.
    pub units: usize,
}
impl Index<NameId> for Names {
    type Output = JsString;
    fn index(&self, id: NameId) -> &JsString {
        &self.list[id.0 as usize].text
    }
}

#[derive(Clone, Copy)]
struct Slot {
    /// Kept so that growing need not read the names again.
    hash: u32,
    name: Link,
}

const SHAPES: usize = 256;

/// A number below [`SHAPES`] from the length and the ends of a name.
fn shape(name: &JsString) -> usize {
    let units = name.units();
    let ends = [units.first(), units.iter().nth_back(1), units.last()];
    let mix = ends.iter().fold(units.len(), |mix, unit| {
        mix.wrapping_mul(31) ^ unit.map_or(0, |&unit| usize::from(unit))
    });
    mix % SHAPES
}

/// Finds the names a document already has while it is being built.
#[derive(Default)]
pub(crate) struct Interner {
    pub names: Names,
    latest: Option<NameId>,
    /// Open addressing by hash, at most half full. Unused while there are few names.
    table: Vec<Slot>,
    /// Where to look first: the last name of each rough shape. Used along with the table,
    /// whose hash withstands hostile input but takes longer.
    recent: Vec<Link>,
    hasher: RandomState,
    /// What `seen_in` was before a container still open replaced it.
    replaced: Vec<(NameId, Link)>,
}
impl Interner {
    pub(crate) fn intern(&mut self, name: Cow<'_, JsString>) -> Result<NameId, CoreError> {
        self.names.units = self.names.units.saturating_add(name.len() + 4);
        let guess = self.latest.map(|id| self.names.list[id.0 as usize].after);
        let id = match guess {
            Some(guess) if self.names[guess] == *name => return Ok(self.follow(guess)),
            _ => self.look_up(name)?,
        };
        if let Some(latest) = self.latest {
            self.names.list[latest.0 as usize].after = id;
        }
        Ok(self.follow(id))
    }
    fn follow(&mut self, id: NameId) -> NameId {
        self.latest = Some(id);
        id
    }

    /// Whether a container already has a name. Notes it if not. The container must be the
    /// innermost open one.
    pub(crate) fn is_repeated(&mut self, id: NameId, container: NodeId) -> Result<bool, CoreError> {
        let name = &mut self.names.list[id.0 as usize];
        let container = Link::to(container.0);
        if name.seen_in == container {
            return Ok(true);
        }
        let before = std::mem::replace(&mut name.seen_in, container);
        if before != Link::NONE {
            push(&mut self.replaced, (id, before))?;
        }
        Ok(false)
    }
    /// To be passed to [`leave`](Self::leave) when the container opened now closes.
    pub(crate) fn enter(&self) -> usize {
        self.replaced.len()
    }
    pub(crate) fn leave(&mut self, entered: usize) {
        for (id, before) in self.replaced.drain(entered..).rev() {
            self.names.list[id.0 as usize].seen_in = before;
        }
    }

    fn look_up(&mut self, name: Cow<'_, JsString>) -> Result<NameId, CoreError> {
        let count = self.names.list.len();
        let id = NameId(count as u32);
        if count < SCANNED_NAMES {
            let mut known = self.names.list.iter();
            if let Some(found) = known.position(|known| known.text == *name) {
                return Ok(NameId(found as u32));
            }
        } else {
            if count >= self.table.len() / 2 {
                self.grow()?;
            }
            let shape = shape(&name);
            if let Some(known) = self.recent[shape].get() {
                if self.names.list[known].text == *name {
                    return Ok(NameId(known as u32));
                }
            }
            let hash = self.hash(&name);
            let mask = self.table.len() - 1;
            let mut at = hash as usize & mask;
            while let Some(known) = self.table[at].name.get() {
                if self.table[at].hash == hash && self.names.list[known].text == *name {
                    self.recent[shape] = Link::to(known);
                    return Ok(NameId(known as u32));
                }
                at = (at + 1) & mask;
            }
            self.table[at] = Slot {
                hash,
                name: Link(id.0),
            };
            self.recent[shape] = Link(id.0);
        }
        let name = Name {
            text: name.into_owned(),
            after: id,
            seen_in: Link::NONE,
        };
        // A name takes a node, and those were counted, so its index fits.
        push(&mut self.names.list, name)?;
        Ok(id)
    }

    fn hash(&self, name: &JsString) -> u32 {
        self.hasher.hash_one(name.units()) as u32
    }

    fn grow(&mut self) -> Result<(), CoreError> {
        let size = (self.table.len() * 2).max(SCANNED_NAMES * 4);
        let mut table = Vec::new();
        table
            .try_reserve_exact(size)
            .map_err(|_| CoreError::Allocation)?;
        let free = Slot {
            hash: 0,
            name: Link::NONE,
        };
        table.resize(size, free);
        let mut place = |slot: Slot| {
            let mut at = slot.hash as usize & (size - 1);
            while table[at].name != Link::NONE {
                at = (at + 1) & (size - 1);
            }
            table[at] = slot;
        };
        if self.table.is_empty() {
            self.recent
                .try_reserve_exact(SHAPES)
                .map_err(|_| CoreError::Allocation)?;
            self.recent.resize(SHAPES, Link::NONE);
            for (known, name) in self.names.list.iter().enumerate() {
                place(Slot {
                    hash: self.hash(&name.text),
                    name: Link::to(known),
                });
            }
        } else {
            let taken = self.table.iter().filter(|slot| slot.name != Link::NONE);
            taken.for_each(|slot| place(*slot));
        }
        self.table = table;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a value costs, which is the point of this module.
    #[test]
    fn a_node_takes_40_bytes_on_32_bit_targets_and_48_on_64_bit_ones() {
        let expected = if cfg!(target_pointer_width = "32") {
            40
        } else {
            48
        };
        assert_eq!(std::mem::size_of::<Node>(), expected);
    }

    #[test]
    fn names_are_found_again_whatever_their_order_and_number() -> Result<(), CoreError> {
        let mut interner = Interner::default();
        let name = |index: usize| JsString::from(format!("name {index}"));
        for count in [1, 15, 16, 17, 24, 25, 100, 5000] {
            // In order, then in reverse, so that guesses hold and then fail.
            for index in (0..count).chain((0..count).rev()) {
                assert_eq!(
                    interner.intern(Cow::Owned(name(index)))?,
                    NameId(index as u32)
                );
            }
            assert_eq!(interner.names.list.len(), count);
        }
        assert_eq!(interner.names[NameId(4321)], name(4321));
        Ok(())
    }
}
