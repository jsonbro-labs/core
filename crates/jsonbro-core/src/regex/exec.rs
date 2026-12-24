//! The backtracking matcher.

use super::units::{fold, is_newline, is_word};
use super::{Insn, Loop, Regex, UNBOUNDED};
use crate::bounds::{check_limit, push};
use crate::{CoreError, Resource};
use std::ops::Range;

/// Most entries kept for backtracking, 128 MiB. V8 also gives up, on lines up
/// to about three times as long.
const MAX_STACK: usize = 1 << 23;

/// A group that has not matched. Others end where they start, or later.
const UNSET: (u32, u32) = (1, 0);

/// What to do when the attempt fails after this point, newest first.
#[derive(Debug, Clone, Copy)]
enum Entry {
    /// Go on from an instruction.
    Go { ip: u32, at: u32 },
    /// Leave the loop at `ip`, restoring what it was before its latest pass.
    Leave { ip: u32, before: Pass },
    /// Pass through the loop at `ip` once more.
    Enter { ip: u32, at: u32 },
    /// Go on from `ip`, with a repeated unit less each time until `last`.
    Fewer { ip: u32, at: u32, last: u32 },
    /// Take the unit repeated by `ip` once more, at most `left` times.
    More { ip: u32, at: u32, left: u32 },
    /// Restore a loop.
    Loop { id: u32, before: Pass },
    /// Restore a group's text.
    Group { group: u32, before: (u32, u32) },
    /// Restore where a group was entered.
    Start { group: u32, before: u32 },
}
/// How often a loop was passed through, and where its latest pass began.
#[derive(Debug, Clone, Copy, Default)]
struct Pass {
    count: u32,
    at: u32,
}
/// A lookaround being tried.
#[derive(Debug, Clone, Copy)]
struct Look {
    ip: u32,
    at: u32,
    /// Direction outside it.
    back: bool,
    /// Entries that belong to what precedes it.
    base: usize,
}
/// Where an attempt is.
#[derive(Clone, Copy)]
struct State {
    ip: u32,
    at: u32,
    back: bool,
}
impl State {
    /// Go on elsewhere if possible.
    fn go(&mut self, ip: u32, at: Option<u32>) -> bool {
        self.ip = ip;
        self.at = at.unwrap_or(self.at);
        at.is_some()
    }
}

/// Finds a pattern in one text after another, until its work limit is reached.
/// After an error it must not be used again.
#[derive(Debug)]
pub(crate) struct Matcher<'a> {
    regex: &'a Regex,
    limit: usize,
    pub(super) left: usize,
    stack: Vec<Entry>,
    looks: Vec<Look>,
    loops: Vec<Pass>,
    groups: Vec<(u32, u32)>,
    /// Where each group was last entered.
    starts: Vec<u32>,
}
impl<'a> Matcher<'a> {
    /// `limit` counts instructions, and units where one looks at several.
    pub(crate) fn new(regex: &'a Regex, limit: usize) -> Result<Self, CoreError> {
        Ok(Self {
            regex,
            limit,
            left: limit,
            stack: Vec::new(),
            looks: Vec::new(),
            loops: filled(regex.loops, Pass::default())?,
            groups: filled(regex.groups, UNSET)?,
            starts: filled(regex.groups, 0)?,
        })
    }

    /// The first match that starts at `from` or later. The text has at most
    /// `u32::MAX` units.
    pub(crate) fn find(
        &mut self,
        text: &[u16],
        from: usize,
    ) -> Result<Option<Range<usize>>, CoreError> {
        let first = self.regex.insns[0];
        for start in from..=text.len() {
            if first.takes_one_unit() && !text.get(start).is_some_and(|&u| self.takes(first, u)) {
                self.spend(1)?;
                continue;
            }
            if let Some(end) = self.attempt(text, start as u32)? {
                return Ok(Some(start..end as usize));
            }
        }
        Ok(None)
    }

    fn spend(&mut self, work: usize) -> Result<(), CoreError> {
        let requested = work.saturating_add(self.limit - self.left);
        check_limit(Resource::Work, self.limit, requested)?;
        self.left -= work;
        Ok(())
    }

    fn save(&mut self, entry: Entry) -> Result<(), CoreError> {
        check_limit(Resource::Work, MAX_STACK, self.stack.len() + 1)?;
        push(&mut self.stack, entry)
    }

    fn takes(&self, insn: Insn, unit: u16) -> bool {
        match insn {
            Insn::Unit(wanted) => unit == wanted,
            Insn::Variants(wanted) => wanted.contains(&unit),
            Insn::Set(set) => self.regex.sets[set as usize].contains(unit),
            _ => false,
        }
    }

    /// The position past the next unit, if the instruction takes it.
    fn take(&self, insn: Insn, text: &[u16], at: u32, back: bool) -> Option<u32> {
        let (unit, past) = next(text, at, back)?;
        self.takes(insn, unit).then_some(past)
    }

    /// Match from one position. Returns the end of the match.
    fn attempt(&mut self, text: &[u16], start: u32) -> Result<Option<u32>, CoreError> {
        let regex = self.regex;
        let mut state = State {
            ip: 0,
            at: start,
            back: false,
        };
        loop {
            self.spend(1)?;
            let State { ip, at, back } = state;
            let matched = match regex.insns[ip as usize] {
                Insn::Goal => {
                    let Some(look) = self.looks.pop() else {
                        self.spend(self.groups.len())?;
                        self.stack.clear();
                        self.groups.fill(UNSET);
                        return Ok(Some(at));
                    };
                    self.reached(look, &mut state)?
                }
                insn @ (Insn::Unit(_) | Insn::Variants(_) | Insn::Set(_)) => {
                    state.go(ip + 1, self.take(insn, text, at, back))
                }
                Insn::Start { multiline } => {
                    let before = next(text, at, true);
                    state.ip += 1;
                    before.is_none_or(|(unit, _)| multiline && is_newline(unit))
                }
                Insn::End { multiline } => {
                    let after = next(text, at, false);
                    state.ip += 1;
                    after.is_none_or(|(unit, _)| multiline && is_newline(unit))
                }
                Insn::Word { negate } => {
                    let [before, after] = [true, false]
                        .map(|back| next(text, at, back).is_some_and(|(unit, _)| is_word(unit)));
                    state.ip += 1;
                    (before != after) != negate
                }
                Insn::Split(second) => {
                    self.save(Entry::Go {
                        ip: ip + second,
                        at,
                    })?;
                    state.go(ip + 1, Some(at))
                }
                Insn::Jump(target) => state.go(ip + target, Some(at)),
                Insn::Loop(fields) => {
                    self.save(Entry::Loop {
                        id: fields.id,
                        before: self.loops[fields.id as usize],
                    })?;
                    self.loops[fields.id as usize] = Pass { count: 0, at };
                    self.turn(ip, fields, &mut state)?
                }
                Insn::Again(distance) => {
                    let begin = ip - distance;
                    match regex.insns[begin as usize] {
                        Insn::Loop(fields) => self.turn(begin, fields, &mut state)?,
                        _ => false,
                    }
                }
                Insn::Repeat { min, max, greedy } => {
                    self.repeat(text, (min, max, greedy), &mut state)?
                }
                Insn::Open(group) => {
                    let before = std::mem::replace(&mut self.starts[group as usize], at);
                    self.save(Entry::Start { group, before })?;
                    state.go(ip + 1, Some(at))
                }
                Insn::Close(group) => {
                    let start = self.starts[group as usize];
                    self.set_group(group, if back { (at, start) } else { (start, at) })?;
                    state.go(ip + 1, Some(at))
                }
                Insn::Reset(from, to) => {
                    self.spend((to - from) as usize)?;
                    for group in from..to {
                        if self.groups[group as usize] != UNSET {
                            self.set_group(group, UNSET)?;
                        }
                    }
                    state.go(ip + 1, Some(at))
                }
                Insn::Back { group, ignore_case } => {
                    let end = self.again(text, &[group], ignore_case, state)?;
                    state.go(ip + 1, end)
                }
                Insn::Named { name, ignore_case } => {
                    let end = self.again(text, &regex.names[name as usize], ignore_case, state)?;
                    state.go(ip + 1, end)
                }
                Insn::Look { back: inner, .. } => {
                    let base = self.stack.len();
                    push(&mut self.looks, Look { ip, at, back, base })?;
                    state.back = inner;
                    state.go(ip + 1, Some(at))
                }
            };
            if !matched && !self.backtrack(text, &mut state)? {
                return Ok(None);
            }
        }
    }

    /// Return to the latest choice, undoing everything since. False if there is none.
    fn backtrack(&mut self, text: &[u16], state: &mut State) -> Result<bool, CoreError> {
        loop {
            let base = self.looks.last().map_or(0, |look| look.base);
            if self.stack.len() == base {
                // Every way through the lookaround, or the pattern, has failed.
                let Some(look) = self.looks.pop() else {
                    return Ok(false);
                };
                state.back = look.back;
                if let Insn::Look {
                    negate: true, next, ..
                } = self.regex.insns[look.ip as usize]
                {
                    return Ok(state.go(look.ip + next, Some(look.at)));
                }
                continue;
            }
            self.spend(1)?;
            let Some(entry) = self.stack.pop() else {
                return Ok(false);
            };
            match entry {
                Entry::Go { ip, at } => return Ok(state.go(ip, Some(at))),
                Entry::Leave { ip, before } => {
                    if let Insn::Loop(fields) = self.regex.insns[ip as usize] {
                        let pass = &mut self.loops[fields.id as usize];
                        let at = std::mem::replace(pass, before).at;
                        return Ok(state.go(ip + fields.exit, Some(at)));
                    }
                }
                Entry::Enter { ip, at } => {
                    if let Insn::Loop(fields) = self.regex.insns[ip as usize] {
                        let before = self.enter(fields.id, at);
                        self.save(Entry::Loop {
                            id: fields.id,
                            before,
                        })?;
                        return Ok(state.go(ip + 1, Some(at)));
                    }
                }
                Entry::Fewer { ip, at, last } => {
                    let step = |at: u32| if at > last { at - 1 } else { at + 1 };
                    let (first, mut at) = (at, at);
                    let insn = self.regex.insns[ip as usize];
                    if insn.takes_one_unit() {
                        // Pass over units that would fail at once.
                        while at != last && self.take(insn, text, at, state.back).is_none() {
                            at = step(at);
                        }
                        self.spend(at.abs_diff(first) as usize)?;
                    }
                    if at != last {
                        let at = step(at);
                        self.save(Entry::Fewer { ip, at, last })?;
                    }
                    return Ok(state.go(ip, Some(at)));
                }
                Entry::More { ip, at, left } => {
                    let insn = self.regex.insns[ip as usize + 1];
                    if let Some(at) = self.take(insn, text, at, state.back) {
                        if left > 1 {
                            let left = if left == UNBOUNDED { left } else { left - 1 };
                            self.save(Entry::More { ip, at, left })?;
                        }
                        return Ok(state.go(ip + 2, Some(at)));
                    }
                }
                undo => self.undo(undo),
            }
        }
    }

    fn undo(&mut self, entry: Entry) {
        match entry {
            Entry::Loop { id, before } => self.loops[id as usize] = before,
            Entry::Group { group, before } => self.groups[group as usize] = before,
            Entry::Start { group, before } => self.starts[group as usize] = before,
            _ => {}
        }
    }

    /// The inside of a lookaround matched. Its other ways to match no longer count.
    fn reached(&mut self, look: Look, state: &mut State) -> Result<bool, CoreError> {
        self.spend(self.stack.len() - look.base)?;
        let Insn::Look { negate, next, .. } = self.regex.insns[look.ip as usize] else {
            return Ok(false);
        };
        state.back = look.back;
        if negate {
            while self.stack.len() > look.base {
                if let Some(entry) = self.stack.pop() {
                    self.undo(entry);
                }
            }
            return Ok(false);
        }
        let mut kept = look.base;
        for index in look.base..self.stack.len() {
            if let Entry::Group { .. } = self.stack[index] {
                self.stack[kept] = self.stack[index];
                kept += 1;
            }
        }
        self.stack.truncate(kept);
        Ok(state.go(look.ip + next, Some(look.at)))
    }

    /// Decide whether to pass through a loop once more.
    fn turn(&mut self, ip: u32, fields: Loop, state: &mut State) -> Result<bool, CoreError> {
        let at = state.at;
        let pass = self.loops[fields.id as usize];
        if pass.count > fields.min && pass.at == at {
            // An optional pass that takes nothing is as good as none.
            return Ok(false);
        }
        let may_enter = pass.count < fields.max || fields.max == UNBOUNDED;
        let may_leave = pass.count >= fields.min;
        if may_leave && !(may_enter && fields.greedy) {
            if may_enter {
                self.save(Entry::Enter { ip, at })?;
            }
            return Ok(state.go(ip + fields.exit, Some(at)));
        }
        let before = self.enter(fields.id, at);
        self.save(if may_leave {
            Entry::Leave { ip, before }
        } else {
            Entry::Loop {
                id: fields.id,
                before,
            }
        })?;
        Ok(state.go(ip + 1, Some(at)))
    }

    fn enter(&mut self, id: u32, at: u32) -> Pass {
        let pass = &mut self.loops[id as usize];
        let count = pass.count.saturating_add(1);
        std::mem::replace(pass, Pass { count, at })
    }

    fn repeat(
        &mut self,
        text: &[u16],
        (min, max, greedy): (u32, u32, bool),
        state: &mut State,
    ) -> Result<bool, CoreError> {
        let State { ip, at, back } = *state;
        let insn = self.regex.insns[ip as usize + 1];
        let most = match if greedy { max } else { min } {
            UNBOUNDED => usize::MAX,
            most => most as usize,
        };
        let taken = |&unit: &u16| self.takes(insn, unit);
        let (before, after) = text.split_at(at as usize);
        let run = if back {
            let rest = before.iter().rev().take(most);
            rest.copied().take_while(taken).count()
        } else {
            let rest = after.iter().take(most);
            rest.copied().take_while(taken).count()
        } as u32;
        self.spend(run as usize)?;
        if run < min {
            return Ok(false);
        }
        let ahead = |units: u32| if back { at - units } else { at + units };
        if !greedy && min < max {
            self.save(Entry::More {
                ip,
                at: ahead(run),
                left: if max == UNBOUNDED { max } else { max - min },
            })?;
        } else if run > min {
            self.save(Entry::Fewer {
                ip: ip + 2,
                at: ahead(run - 1),
                last: ahead(min),
            })?;
        }
        Ok(state.go(ip + 2, Some(ahead(run))))
    }

    fn set_group(&mut self, group: u32, range: (u32, u32)) -> Result<(), CoreError> {
        let before = std::mem::replace(&mut self.groups[group as usize], range);
        self.save(Entry::Group { group, before })
    }

    /// Match what one of these groups matched, or nothing if none has. Returns the end.
    fn again(
        &mut self,
        text: &[u16],
        groups: &[u32],
        ignore_case: bool,
        state: State,
    ) -> Result<Option<u32>, CoreError> {
        self.spend(groups.len())?;
        let mut ranges = groups.iter().map(|&group| self.groups[group as usize]);
        let Some((start, end)) = ranges.find(|&range| range != UNSET) else {
            return Ok(Some(state.at));
        };
        let units = end - start;
        let target = if state.back {
            state.at.checked_sub(units).map(|from| (from, from))
        } else {
            state.at.checked_add(units).map(|to| (state.at, to))
        };
        let Some((from, next)) = target else {
            return Ok(None);
        };
        let earlier = &text[start as usize..end as usize];
        let Some(here) = text.get(from as usize..from as usize + earlier.len()) else {
            return Ok(None);
        };
        let mut pairs = earlier.iter().zip(here);
        let differs = if ignore_case {
            pairs.position(|(&a, &b)| fold(a) != fold(b))
        } else {
            pairs.position(|(a, b)| a != b)
        };
        // Only units that were compared count. Most references differ early.
        self.spend(differs.unwrap_or(earlier.len()))?;
        Ok(differs.is_none().then_some(next))
    }
}

/// The unit on one side of a position, and the position past it.
fn next(text: &[u16], at: u32, back: bool) -> Option<(u16, u32)> {
    let index = if back { at.checked_sub(1)? } else { at };
    let unit = *text.get(index as usize)?;
    Some((unit, if back { index } else { index + 1 }))
}

fn filled<T: Clone>(count: u32, value: T) -> Result<Vec<T>, CoreError> {
    let mut out = Vec::new();
    out.try_reserve_exact(count as usize)
        .map_err(|_| CoreError::Allocation)?;
    out.resize(count as usize, value);
    Ok(out)
}
