# JSONBro Core — Migration v0

Status: INCOMPLETE. The library is finished and verified locally. Delivery is not: see
"What is missing".
Branch: `develop`, which continues `migration/core-v0`.
Library code: complete in `1c9fdcf`. D-013, D-014 and faster text search came after it, on
`develop`.
Pull request: [jsonbro-labs/core#1](https://github.com/jsonbro-labs/core/pull/1), open into `main`, not merged.
Licence: MIT, confirmed by the user on 2026-12-24.
Upstream reference commit: `4fa38f00ea70917bcb5e467ace4509f5bf44befb`.

## What is missing

A passing macOS job on GitHub Actions. For `c97f328`, `d1eb174` and `1c9fdcf` no machine was
available and the job was cancelled without starting. Every other job passed for `1c9fdcf`. The
tests pass on a Mac locally.

## Features

P0 features verified, all nine of the plan: parsing with repair, repair reports, formatting
and compact output, line-delimited records, tree with paths and folds, graph, search,
comparison, and applying selected changes. Highlighting, which the mandate also asks for, is
verified too.

P1 features verified: none.

Deferred features, postponed by the user on 2026-12-24: undo history, incremental and
streaming parsing, and node identity across edits. The old `revertDiff` function is also
left out: the extension never uses it. Applying all changes but one has the same purpose.

Accepted deviations from the TypeScript version:

- E-001: every name in a document is ordinary data, `__proto__` included.
- E-002: a line that only closes a bracket is refused as a tree node. The original gives a
  wrong path for it.
- E-003: a regular expression that would freeze the extension stops with an error, and so
  does one with more than 256 nested groups. Smaller differences are in the discrepancy
  register in [PLAN.md](PLAN.md).
- E-004: a number keeps its digits where the original would round it or replace it by null,
  as with long identifiers and `1e400`. Two such numbers that differ now count as different.

## Evidence

All local, on one Mac with an M4 processor, on 2026-12-24. Details and method are in
[VERIFICATION.md](VERIFICATION.md).

| | |
|---|---|
| Unit tests | 39 passed |
| Integration tests | 57 passed |
| Documentation examples | 12 passed |
| Golden parity tests | 133 of 145 match, four of them with an approved deviation applied; 5 more follow E-001 and 5 E-004; 2 cannot be expressed in the API |
| Generated comparison with the original | 652,036 natively and 326,036 in WebAssembly, no differences |
| Property tests | 1,000 cases passed; they catch all 33 planted faults |
| Fuzzing | 209,114 cases on the final rules, with overflow checks, no failure |
| WebAssembly build | passes, and runs the generated comparison |
| GitHub Actions | `1c9fdcf`: Linux, Windows, WebAssembly, minimum Rust version, oracle and usage monitor passed; macOS never started |

## Performance summary

12 MB and 1.2 million values, median times:

| | Rust | TypeScript |
|---|---|---|
| Parse and format | 170 ms | 491 ms |
| Repair and format | 187 ms | 535 ms |
| Compare | 138 ms | 123 ms |
| Apply all changes | 72 ms | 69 ms |
| Search for text | 54 ms | 52 ms |
| Search with a regular expression | 120 ms | 37 ms |

Opening a document is almost three times as fast. Comparing, applying and searching for text
take about as long. This regular expression takes more than three times as long, and in
WebAssembly some take ten times.

Memory consumption: a parsed document keeps about 70 bytes for each value, 86 MB here, its
text included. In WebAssembly, parsing and formatting takes 196 MB for 12 MB and 405 MB for
25 MB. Before the nodes were made smaller (D-013) it was 305, 423 and 848 MB.

## Known limitations

- WebAssembly cannot pass 4 GB. Documents of 60 MB take about 1 GB there.
- By default a document may have 10 million values. Near that, the nodes take about 0.5 GB.
  An ordinary 64 MB document has fewer, but 25 MB of single digits in one array has more.
- Applying every change need not give the new document exactly: records matched by their
  identifier keep their old order, as in the original.
- Regular expressions are slower than in V8, and stop at a work limit.
- The whole document is read at once, and every edit means parsing again.
- Only one application uses the interface so far, the unreleased VS Code extension, so
  expect it to change.

## Architecture decisions

D-006 to D-015 in [PLAN.md](PLAN.md). In short: this repository holds the library only; a
document is a flat list of nodes with source positions; text is in UTF-16 units; a formatted
line identifies a tree node; errors are typed, and reading, formatting, searching and
comparing have limits; search uses a
corrected copy of the `regress` engine; `serde` and `ryu-js` are the only dependencies.

## Recommendations

**For JSONBro TUI.** Depend on the crate directly. Keep one `FormattedDocument` and one
`Folds` for each view, and ask `lines_at` for the rows on screen only, which takes
microseconds. Color them with `line_tokens`. Convert UTF-16 columns to terminal cells in the
application. Parse, search and compare on a second thread, and drop a result that is no
longer wanted, because a running operation cannot be cancelled. A smaller `max_work` stops
slow regular expressions sooner; it has no effect on plain text.

**For a native GUI.** Use the same design. `Folds::graph` gives the nodes and links of the graph;
positions and drawing belong to the application. If the interface is a web view, use the web
app below and call the native library for documents too large for WebAssembly.

**For WebAssembly and a website.** Build one static application that runs the library in a
web worker, and wrap it for the desktop later if wanted. Documents then stay on the user's
machine. Keep the document inside the module and send only visible rows to the page. Lower
`Limits` for browser tabs, and start a new worker for a new large document, since a module
never gives memory back. The JavaScript bindings belong in their own small package.

**For the VS Code extension.** A local copy of the extension now runs entirely on this
library in WebAssembly: formatting, search, folding, the graph, comparison and patching. In
VS Code, opening 12 MB took 291 ms against 598 ms and comparing two 1 MB documents 112 ms
against 142 ms (medians of two rounds). Finding text took about as long as before, regular
expressions longer. The extension must keep its own checks for the size of compared
documents and for its settings, and its release has to build this library from a fixed
version.

## Outstanding human decisions

Whether and when to merge the pull request. The mandate leaves that to a person.
