//! JavaScript regular expressions as search needs them: UTF-16 units, no `u` flag.
//!
//! Derived from [`regress`](https://github.com/ridiculousfish/regress) 0.12.0 under its
//! MIT licence, in `LICENSE-regress`. Only the backtracking matcher for 16-bit units
//! remains. Changed for this crate:
//! - case is ignored by JavaScript's rule without `u`, in literals, classes and
//!   references alike;
//! - whatever a match attempt changes is recorded and undone when it backtracks, so loops
//!   inside loops end and a group's earlier text is still there;
//! - syntax follows JavaScript without `u`, with V8's error texts, and is turned into
//!   instructions without a tree in between;
//! - matching is counted against a limit, nesting is limited, and memory is requested
//!   fallibly.

mod exec;
mod names;
mod parse;
#[cfg(test)]
mod tests;
mod units;

pub(crate) use exec::Matcher;

use units::Set;

/// Most groups inside each other, of any kind.
pub(crate) const MAX_NESTING: usize = 256;

/// A count without an upper bound. Larger ones are taken for this, as V8 does.
const UNBOUNDED: u32 = i32::MAX as u32;

/// A compiled pattern.
#[derive(Debug, Default)]
pub(crate) struct Regex {
    insns: Vec<Insn>,
    sets: Vec<Set>,
    /// For each group name, the groups that have it. At most one has matched.
    names: Vec<Vec<u32>>,
    loops: u32,
    groups: u32,
}

/// Targets are distances from the instruction itself, so that a piece can be moved.
#[derive(Debug, Clone, Copy)]
enum Insn {
    /// The end of the pattern, or of a lookaround.
    Goal,
    /// One unit.
    Unit(u16),
    /// Any of four units, repeated to fill the array.
    Variants([u16; 4]),
    /// A unit in the set with this index.
    Set(u32),
    /// `^`
    Start {
        multiline: bool,
    },
    /// `$`
    End {
        multiline: bool,
    },
    /// `\b` or `\B`
    Word {
        negate: bool,
    },
    /// Go on, and from there if that fails.
    Split(u32),
    Jump(u32),
    /// Reach a loop from outside.
    Loop(Loop),
    /// Finish a pass of the loop that starts this far back.
    Again(u32),
    /// Repeat the next instruction, which takes one unit.
    Repeat {
        min: u32,
        max: u32,
        greedy: bool,
    },
    /// Enter a capture group.
    Open(u32),
    /// Leave a capture group.
    Close(u32),
    /// Forget these capture groups, from the first up to the second.
    Reset(u32, u32),
    /// What a group matched, again.
    Back {
        group: u32,
        ignore_case: bool,
    },
    /// What the group with this name matched, again.
    Named {
        name: u32,
        ignore_case: bool,
    },
    /// A lookaround, up to its own goal just before `next`.
    Look {
        back: bool,
        negate: bool,
        next: u32,
    },
}
impl Insn {
    fn takes_one_unit(self) -> bool {
        matches!(self, Self::Unit(_) | Self::Variants(_) | Self::Set(_))
    }
}
#[derive(Debug, Clone, Copy)]
struct Loop {
    id: u32,
    min: u32,
    max: u32,
    greedy: bool,
    exit: u32,
}
