//! Lining up two arrays, so that one insertion reads as one change.

use crate::bounds::push;
use crate::value::ValueNode;
use crate::{CoreError, LongNumber, NodeKind, Scalar, Value};
use std::collections::{HashMap, HashSet};

/// Property names tried in turn for matching records.
const IDENTITY_NAMES: [&str; 5] = ["id", "_id", "uuid", "key", "name"];

/// One step in turning the old array into the new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// The elements correspond, equal or not.
    Pair {
        old: usize,
        new: usize,
    },
    Remove {
        old: usize,
    },
    /// The element belongs before the old position `anchor`.
    Add {
        new: usize,
        anchor: usize,
    },
}

/// A value's structure, with children replaced by their class.
#[derive(PartialEq, Eq, Hash)]
enum Shape<'a> {
    Null,
    Boolean(bool),
    Number(u64),
    LongNumber(&'a LongNumber),
    String(&'a [u16]),
    Array(Vec<u32>),
    /// Sorted by name: property order does not matter.
    Object(Vec<(&'a [u16], u32)>),
}
/// Numbers every distinct value, so that equality is one comparison at any depth.
///
/// The reference builds a canonical string for each array element instead. Its
/// strings are equal exactly when these classes are.
#[derive(Default)]
pub(crate) struct Classes<'a> {
    known: HashMap<Shape<'a>, u32>,
}
impl<'a> Classes<'a> {
    /// The class of each of a value's nodes.
    pub(crate) fn of(&mut self, value: &'a Value) -> Result<Vec<u32>, CoreError> {
        let mut classes = Vec::new();
        classes
            .try_reserve_exact(value.nodes.len())
            .map_err(|_| CoreError::Allocation)?;
        classes.resize(value.nodes.len(), 0);
        // Children are stored after their parent, so they are classed before it.
        for (index, node) in value.nodes.iter().enumerate().rev() {
            let shape = shape(node, &classes)?;
            self.known
                .try_reserve(1)
                .map_err(|_| CoreError::Allocation)?;
            let next = u32::try_from(self.known.len()).map_err(|_| CoreError::Allocation)?;
            classes[index] = *self.known.entry(shape).or_insert(next);
        }
        Ok(classes)
    }
}
fn shape<'a>(node: &'a ValueNode, classes: &[u32]) -> Result<Shape<'a>, CoreError> {
    Ok(match &node.kind {
        NodeKind::Scalar(Scalar::Null) => Shape::Null,
        NodeKind::Scalar(Scalar::Boolean(value)) => Shape::Boolean(*value),
        // Adding zero makes negative zero positive: they are equal in JavaScript.
        NodeKind::Scalar(Scalar::Number(value)) => Shape::Number((value + 0.0).to_bits()),
        NodeKind::Scalar(Scalar::LongNumber(value)) => Shape::LongNumber(value),
        NodeKind::Scalar(Scalar::String(value)) => Shape::String(value.units()),
        NodeKind::Array => {
            let mut elements = Vec::new();
            for (_, child) in &node.children {
                push(&mut elements, classes[*child])?;
            }
            Shape::Array(elements)
        }
        NodeKind::Object => {
            let mut properties = Vec::new();
            for (key, child) in &node.children {
                let name = key.as_ref().map_or(&[][..], |key| key.units());
                push(&mut properties, (name, classes[*child]))?;
            }
            properties.sort_unstable();
            Shape::Object(properties)
        }
    })
}

/// A value with its classes.
#[derive(Clone, Copy)]
pub(crate) struct Side<'a> {
    pub value: &'a Value,
    pub classes: &'a [u32],
}
impl Side<'_> {
    /// Classes of an array's elements.
    fn elements(&self, array: usize) -> Result<Vec<u32>, CoreError> {
        let mut out = Vec::new();
        for (_, child) in &self.value.nodes[array].children {
            push(&mut out, self.classes[*child])?;
        }
        Ok(out)
    }
    /// Classes of one property across an array of records, if every element is an
    /// object, has it as a scalar other than null, and no two share a value.
    fn identities(&self, array: usize, name: &str) -> Result<Option<Vec<u32>>, CoreError> {
        let nodes = &self.value.nodes;
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for (_, element) in &nodes[array].children {
            if nodes[*element].kind != NodeKind::Object {
                return Ok(None);
            }
            let named = |(key, _): &&(Option<crate::JsString>, usize)| {
                key.as_ref()
                    .is_some_and(|key| key.units().iter().copied().eq(name.encode_utf16()))
            };
            let Some((_, child)) = nodes[*element].children.iter().find(named) else {
                return Ok(None);
            };
            let class = self.classes[*child];
            seen.try_reserve(1).map_err(|_| CoreError::Allocation)?;
            if matches!(
                nodes[*child].kind,
                NodeKind::Object | NodeKind::Array | NodeKind::Scalar(Scalar::Null)
            ) || !seen.insert(class)
            {
                return Ok(None);
            }
            push(&mut out, class)?;
        }
        Ok(Some(out))
    }
}

/// Line up two arrays, given as node indices.
///
/// Records with a shared unique identity are matched wherever they sit. Otherwise a
/// longest common subsequence decides, unless it would cost more than `budget`.
pub(crate) fn align(
    old: Side<'_>,
    old_array: usize,
    new: Side<'_>,
    new_array: usize,
    budget: usize,
) -> Result<Vec<Step>, CoreError> {
    let empty = |side: Side<'_>, array: usize| side.value.nodes[array].children.is_empty();
    if !empty(old, old_array) && !empty(new, new_array) {
        for name in IDENTITY_NAMES {
            if let Some(before) = old.identities(old_array, name)? {
                if let Some(after) = new.identities(new_array, name)? {
                    return by_identity(&before, &after);
                }
            }
        }
    }
    by_content(&old.elements(old_array)?, &new.elements(new_array)?, budget)
}

/// Old order first, whatever moved; then everything new, after the last old element.
fn by_identity(old: &[u32], new: &[u32]) -> Result<Vec<Step>, CoreError> {
    let mut unmatched = HashMap::new();
    unmatched
        .try_reserve(new.len())
        .map_err(|_| CoreError::Allocation)?;
    unmatched.extend(new.iter().enumerate().map(|(index, class)| (class, index)));
    let mut steps = Vec::new();
    for (index, class) in old.iter().enumerate() {
        let step = match unmatched.remove(class) {
            Some(new) => Step::Pair { old: index, new },
            None => Step::Remove { old: index },
        };
        push(&mut steps, step)?;
    }
    for (index, class) in new.iter().enumerate() {
        if unmatched.contains_key(class) {
            let anchor = old.len();
            push(&mut steps, Step::Add { new: index, anchor })?;
        }
    }
    Ok(steps)
}

fn by_content(old: &[u32], new: &[u32], budget: usize) -> Result<Vec<Step>, CoreError> {
    let shared = old.len().min(new.len());
    let prefix = (0..shared).take_while(|&i| old[i] == new[i]).count();
    let suffix = (1..=shared - prefix)
        .take_while(|&i| old[old.len() - i] == new[new.len() - i])
        .count();
    let (old_end, new_end) = (old.len() - suffix, new.len() - suffix);
    let (old_core, new_core) = (&old[prefix..old_end], &new[prefix..new_end]);

    let mut script = Script::default();
    for i in 0..prefix {
        script.matched(i, i)?;
    }
    let cost = old_core.len().checked_mul(new_core.len());
    if cost.is_some_and(|cost| cost <= budget) {
        common(old_core, new_core, |i, j| {
            script.matched(prefix + i, prefix + j)
        })?;
    }
    for i in 0..suffix {
        script.matched(old_end + i, new_end + i)?;
    }
    script.gap(old.len(), new.len())?;
    Ok(script.steps)
}

/// Collects steps, given the equal elements in order.
#[derive(Default)]
struct Script {
    steps: Vec<Step>,
    /// Elements dealt with so far on each side.
    old: usize,
    new: usize,
}
impl Script {
    fn matched(&mut self, old: usize, new: usize) -> Result<(), CoreError> {
        self.gap(old, new)?;
        (self.old, self.new) = (old + 1, new + 1);
        push(&mut self.steps, Step::Pair { old, new })
    }
    /// Cover what lies before the next match. Pairing one for one makes a replaced
    /// element read as modified; only the surplus is removed or added.
    fn gap(&mut self, old_end: usize, new_end: usize) -> Result<(), CoreError> {
        let paired = (old_end - self.old).min(new_end - self.new);
        for i in 0..paired {
            let (old, new) = (self.old + i, self.new + i);
            push(&mut self.steps, Step::Pair { old, new })?;
        }
        for old in self.old + paired..old_end {
            push(&mut self.steps, Step::Remove { old })?;
        }
        for new in self.new + paired..new_end {
            let anchor = old_end;
            push(&mut self.steps, Step::Add { new, anchor })?;
        }
        Ok(())
    }
}

/// Report the elements of a longest common subsequence, in order.
fn common(
    old: &[u32],
    new: &[u32],
    mut matched: impl FnMut(usize, usize) -> Result<(), CoreError>,
) -> Result<(), CoreError> {
    if old.is_empty() || new.is_empty() {
        return Ok(());
    }
    // lengths[i * width + j] is the length for old[i..] and new[j..].
    let width = new.len() + 1;
    let cells = (old.len() + 1)
        .checked_mul(width)
        .ok_or(CoreError::Allocation)?;
    let mut lengths: Vec<u32> = Vec::new();
    lengths
        .try_reserve_exact(cells)
        .map_err(|_| CoreError::Allocation)?;
    lengths.resize(cells, 0);
    for i in (0..old.len()).rev() {
        let (row, below) = lengths[i * width..(i + 2) * width].split_at_mut(width);
        for j in (0..new.len()).rev() {
            row[j] = if old[i] == new[j] {
                below[j + 1] + 1
            } else {
                below[j].max(row[j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            matched(i, j)?;
            (i, j) = (i + 1, j + 1);
        } else if lengths[(i + 1) * width + j] >= lengths[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse, project_value, ParseOptions};
    use serde_json::{json, Value as Json};

    fn steps(old: &str, new: &str, budget: usize) -> Json {
        let value = |text| project_value(&parse(text, &ParseOptions::default()).unwrap()).unwrap();
        let (old, new) = (value(old), value(new));
        let mut classes = Classes::default();
        let (before, after) = (classes.of(&old).unwrap(), classes.of(&new).unwrap());
        let side = |value, classes| Side { value, classes };
        let steps = align(side(&old, &before), 0, side(&new, &after), 0, budget).unwrap();
        let wire = steps.into_iter().map(|step| match step {
            Step::Pair { old, new } => json!({"kind": "pair", "oldIndex": old, "newIndex": new}),
            Step::Remove { old } => json!({"kind": "remove", "oldIndex": old}),
            Step::Add { new, anchor } => json!({"kind": "add", "newIndex": new, "anchor": anchor}),
        });
        wire.collect()
    }

    /// Alignment is not public, so its goldens are read here.
    #[test]
    fn alignment_matches_the_pinned_reference() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/");
        let read = |kind: &str, name: &str| -> Json {
            let path = format!("{root}{kind}/candidates/c/{name}.json");
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        };
        for name in [
            "c-budget--1",
            "c-budget-0",
            "c-budget-3",
            "c-budget-4",
            "c-duplicates-tie",
            "c-prefix-suffix-budget",
            "c-zip-surplus",
        ] {
            let request = &read("fixtures", name)["request"];
            assert_eq!(request["op"], "align");
            // A negative budget affords nothing, like zero.
            let budget = request["options"]["budget"].as_i64().unwrap_or(1_000_000);
            let (old, new) = (&request["oldValue"], &request["newValue"]);
            let actual = steps(&old.to_string(), &new.to_string(), budget.max(0) as usize);
            assert_eq!(actual, read("golden", name)["result"]["steps"], "{name}");
        }
    }

    #[test]
    fn classes_ignore_property_order_and_the_sign_of_zero_only() {
        let parse = |text| parse(text, &ParseOptions::default()).unwrap();
        let value = project_value(&parse(
            r#"[{"a":0,"b":[1]},{"b":[1],"a":-0},{"b":["1"],"a":0},[1],[[1]],["a",0],null,"null"]"#,
        ))
        .unwrap();
        let classes = Classes::default().of(&value).unwrap();
        let elements: Vec<_> = value.nodes[0]
            .children
            .iter()
            .map(|(_, child)| classes[*child])
            .collect();
        assert_eq!(elements[0], elements[1]);
        let distinct: HashSet<_> = elements.iter().collect();
        assert_eq!(distinct.len(), elements.len() - 1);
    }
}
