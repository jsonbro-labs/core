//! Sets of UTF-16 units, and which units are the same when case is ignored.

use crate::bounds::push;
use crate::CoreError;

/// Ranges of units, both ends included.
pub(super) type Range = (u16, u16);

/// `\w`
pub(super) const WORD: &[Range] = &[(48, 57), (65, 90), (95, 95), (97, 122)];
/// `\d`
pub(super) const DIGIT: &[Range] = &[(48, 57)];
/// `\s`
pub(super) const SPACE: &[Range] = &[
    (0x09, 0x0d),
    (0x20, 0x20),
    (0xa0, 0xa0),
    (0x1680, 0x1680),
    (0x2000, 0x200a),
    (0x2028, 0x2029),
    (0x202f, 0x202f),
    (0x205f, 0x205f),
    (0x3000, 0x3000),
    (0xfeff, 0xfeff),
];
/// What ends a line, and `.` does not match.
pub(super) const NEWLINE: &[Range] = &[(0x0a, 0x0a), (0x0d, 0x0d), (0x2028, 0x2029)];

pub(super) fn is_word(unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|byte| byte == b'_' || byte.is_ascii_alphanumeric())
}
pub(super) fn is_newline(unit: u16) -> bool {
    matches!(unit, 0x0a | 0x0d | 0x2028 | 0x2029)
}

/// What JavaScript compares when it ignores case without the `u` flag: the uppercase
/// unit. A unit whose uppercase is longer, or ASCII while it is not, stays as it is.
pub(super) fn fold(unit: u16) -> u16 {
    if let Ok(byte) = u8::try_from(unit) {
        if byte.is_ascii() {
            return byte.to_ascii_uppercase().into();
        }
    }
    let Some(char) = char::from_u32(unit.into()) else {
        return unit;
    };
    let mut upper = char.to_uppercase();
    match (upper.next().map(|c| u16::try_from(c as u32)), upper.next()) {
        (Some(Ok(upper)), None) if upper >= 128 => upper,
        _ => unit,
    }
}

/// Every unit that [`fold`] changes.
pub(super) struct Folds {
    /// Each unit and what it becomes, in the order of the units.
    by_unit: Vec<Range>,
    /// What each unit becomes and the unit, in the order of the former.
    by_upper: Vec<Range>,
}
impl Folds {
    pub(super) fn new() -> Result<Self, CoreError> {
        let (mut by_unit, mut by_upper) = (Vec::new(), Vec::new());
        for unit in 0..=u16::MAX {
            let upper = fold(unit);
            if upper != unit {
                push(&mut by_unit, (unit, upper))?;
                push(&mut by_upper, (upper, unit))?;
            }
        }
        by_upper.sort_unstable();
        Ok(Self { by_unit, by_upper })
    }
    /// Add every unit that folds to the same as one that is there.
    pub(super) fn close(&self, ranges: &mut Vec<Range>) -> Result<(), CoreError> {
        normalize(ranges);
        // Collect only what is missing: a large set already has nearly all of it.
        let (mut uppers, mut units) = (Vec::new(), Vec::new());
        for &range in ranges.iter() {
            let is_missing = |unit| !(range.0 <= unit && unit <= range.1 || contains(ranges, unit));
            for &(_, upper) in within(&self.by_unit, range) {
                if is_missing(upper) {
                    push(&mut uppers, upper)?;
                }
            }
            for &(_, unit) in within(&self.by_upper, range) {
                if is_missing(unit) {
                    push(&mut units, (unit, unit))?;
                }
            }
        }
        uppers.sort_unstable();
        uppers.dedup();
        for upper in uppers {
            push(&mut units, (upper, upper))?;
            for &(_, unit) in within(&self.by_upper, (upper, upper)) {
                push(&mut units, (unit, unit))?;
            }
        }
        for unit in units {
            push(ranges, unit)?;
        }
        normalize(ranges);
        Ok(())
    }
}

/// The pairs that start with a unit in the range.
fn within(pairs: &[Range], (first, last): Range) -> &[Range] {
    let from = pairs.partition_point(|&(unit, _)| unit < first);
    let to = pairs.partition_point(|&(unit, _)| unit <= last);
    &pairs[from..to]
}

fn contains(ranges: &[Range], unit: u16) -> bool {
    let after = ranges.partition_point(|&(first, _)| first <= unit);
    after > 0 && ranges[after - 1].1 >= unit
}

/// Sort ranges and join those that touch.
fn normalize(ranges: &mut Vec<Range>) {
    ranges.sort_unstable();
    ranges.dedup_by(|next, kept| {
        let joined = u32::from(next.0) <= u32::from(kept.1) + 1;
        if joined {
            kept.1 = kept.1.max(next.1);
        }
        joined
    });
}

/// Add every unit outside the ranges, which are in order and do not touch.
pub(super) fn add_others(out: &mut Vec<Range>, ranges: &[Range]) -> Result<(), CoreError> {
    let mut next = Some(0);
    for &(first, last) in ranges {
        if let Some(from) = next.filter(|&from| from < first) {
            push(out, (from, first - 1))?;
        }
        next = last.checked_add(1);
    }
    next.map_or(Ok(()), |from| push(out, (from, u16::MAX)))
}

/// A set that is only read.
#[derive(Debug)]
pub(super) struct Set {
    /// One bit for each ASCII unit.
    ascii: [u32; 4],
    ranges: Vec<Range>,
}
impl Set {
    pub(super) fn new(mut ranges: Vec<Range>, negate: bool) -> Result<Self, CoreError> {
        normalize(&mut ranges);
        if negate {
            let mut others = Vec::new();
            add_others(&mut others, &ranges)?;
            ranges = others;
        }
        // A pattern can have many sets, so keep no spare room.
        let mut exact = Vec::new();
        exact
            .try_reserve_exact(ranges.len())
            .map_err(|_| CoreError::Allocation)?;
        exact.extend_from_slice(&ranges);
        let ranges = exact;
        let mut ascii = [0; 4];
        for unit in (0..128u16).filter(|&unit| contains(&ranges, unit)) {
            ascii[usize::from(unit / 32)] |= 1 << (unit % 32);
        }
        Ok(Self { ascii, ranges })
    }
    #[cfg(test)]
    pub(super) fn spare(&self) -> usize {
        self.ranges.capacity() - self.ranges.len()
    }
    pub(super) fn contains(&self, unit: u16) -> bool {
        match self.ascii.get(usize::from(unit / 32)) {
            Some(bits) => bits >> (unit % 32) & 1 == 1,
            None => contains(&self.ranges, unit),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_settles_at_once_and_never_reaches_ascii() {
        let mut classes = std::collections::HashMap::<u16, usize>::new();
        for unit in 0..=u16::MAX {
            assert_eq!(fold(fold(unit)), fold(unit), "{unit:#x}");
            assert_eq!(unit < 128, fold(unit) < 128, "{unit:#x}");
            *classes.entry(fold(unit)).or_default() += 1;
        }
        // `Insn::Variants` holds four.
        assert_eq!(classes.values().max(), Some(&4));
    }

    #[test]
    fn negated_sets_cover_both_ends() {
        let set = |ranges: &[Range], negate| Set::new(ranges.to_vec(), negate).unwrap();
        for (ranges, inside, outside) in [
            (&[(0, 5), (4, 9), (10, 10)][..], 10, 11),
            (&[(5, u16::MAX)][..], u16::MAX, 4),
            (&[(127, 128)][..], 128, 129),
        ] {
            for (unit, expected) in [(inside, true), (outside, false)] {
                assert_eq!(set(ranges, false).contains(unit), expected);
                assert_eq!(set(ranges, true).contains(unit), !expected);
            }
        }
        assert!(!set(&[], false).contains(0) && set(&[], true).contains(u16::MAX));
    }
}
