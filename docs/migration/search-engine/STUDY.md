# Which regular expression engine search should use

2026-12-24, local macOS aarch64, Node 24.2.0 (V8 13.6, Unicode 16). Follows
[R-01](../PORTABILITY_RESEARCH.md). Written before any search code. **Status: the user approved
the recommendation, with both limits, on 2026-12-24.** What was built differs from what was
tried here; see D-010 in PLAN and `crates/jsonbro-core/src/regex/`.

## What search needs

The reference compiles what the user types with `new RegExp(term, 'g' or 'gi')` and runs it
on each formatted line (`document-search.ts`). So the engine must read JavaScript patterns
without the `u` flag, match raw UTF-16 units including lone surrogates, support
backreferences and lookaround, work in WebAssembly, and be stoppable.

## Recommendation

Keep a trimmed, corrected copy of `regress` 0.12.0 inside this repository, with a work limit.
Do not use the published crate as it is.

- Published, it can freeze the app and gives wrong matches.
- With about 100 changed lines it agreed with Node in all but 455 of 160,000 random cases;
  see below for what those are.
- Only the parts search uses need to stay. The Unicode property tables, the second matcher
  and the UTF-8 paths can go. The copy must meet this crate's rules: no unsafe code, and
  typed errors for limits and failed allocation. That trimming is not done or measured.

## The four known differences

They are one problem: published `regress` folds case by the wrong table when there is no `u`
flag. Every UTF-16 unit was compared, as a literal and in brackets, ignoring case:

| | Units that differ | With the correction |
|---|---|---|
| Literal | 66 | 6 |
| In brackets | 84 | 6 |

It always matched too much. The one likely to be seen: a search for `i` also finds the
Turkish `ı`. The 6 left are three letter pairs that Node's Unicode 16 does not know in full.

## What the random patterns found

Published `regress`, 30,000 patterns, 4 subjects each: 1,066 cases disagree.

1. **Endless loop.** Entering an inner loop discards its earlier state, so backtracking can
   go round for ever. `((a*)*)*b` on `a`, `((\w*)?,)+;` on `"tags": "a,b,c"` and
   `(\s*(\d*)?,)+$` on `1, 2, 3, x` gave no answer in 10 s; Node answers at once. With the
   state saved, the first takes 48 steps.
2. `\u{61}` is read as `a`. Without `u`, JavaScript reads `u` repeated 61 times.
3. `\ud83d\ude00` becomes one character, which can never match UTF-16 units.
4. `\b*` and `[\k]` beside a named group are accepted. JavaScript rejects them.
5. Repeated group names are accepted in groups that can both take part.

With these corrected, 4 seeds of 40,000: 159,545 agree, with 75,923 patterns valid in Node.
The other 455:

- 440: a named group inside another of the same name. The standard forbids it; Node allows
  some.
- 8: `(?i:…)` and `(?-i:…)`, where Node departs from the standard.
- 3: real `regress` errors, not corrected. Two are a group that refers to itself inside a
  repeat; one is a reference to a repeated group name.
- 4: more than 2 million steps. Three were shrunk; their time also grows exponentially in Node.

## Speed and limits

- 9.6 MB document, 12 patterns, ignoring case: about 40 to 410 ms, against 6 to 247 ms in Node.
  `regress` was slower on all but one.
- Counting steps cost nothing measurable. The heaviest ordinary search, `.*x`, took 251
  million steps over the document.
- Backtracking is exponential for patterns like `(a+)+$` in both engines: Node took 1.3 s on
  27 letters and doubles with about each letter. The extension would freeze; a work limit
  returns an error instead.
- WebAssembly: 482 KB, 135 KB compressed, before trimming. 250 nested groups or lookaheads
  did not exhaust the stack. More than 256 nested groups are refused; Node allows thousands.

## Other candidates

Read about only, not downloaded or run:

- `perex` 0.1.22: on paper the best fit, with a work budget, no unsafe code, no allocation
  and no dependencies. Its own documentation calls it experimental and unstable, and it was
  first published in September 2026.
- `corvus-regex-ecma262` 0.2.7: can stop only by time, and has no stated WebAssembly
  support. First published in October 2026.
- `regex` and `fancy-regex`: not JavaScript's syntax. `regex` has no backreferences or
  lookaround.
- A new engine written here: possible, but all of it would need proving, where the copy is
  already close.

## Decisions this needed

1. The engine itself.
2. The work limit. It is a visible difference: an error where the extension would freeze.
3. The limit of 256 nested groups, and error messages worded differently from V8's.

## Evidence in this folder

`regress-0.12.0.patch` has the corrections as tried, not as they should ship. `fuzz.mjs` and
`run.rs` compare random patterns; `fold.mjs` and `fold.rs` compare case. `Cargo.toml.txt` is
their manifest: it expects the published source in `regress-orig` and a patched copy, renamed
`regress-fix`, beside it. Nothing here is built or tested by this repository.
