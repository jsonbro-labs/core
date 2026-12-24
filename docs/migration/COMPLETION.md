# JSONBro Core — Migration v0

Status: INCOMPLETE. The library is finished and verified locally. Delivery is not: see
"What is missing".
Branch: `migration/core-v0`.
Commit: the one that adds this report. The previous one is `d1eb174`.
Pull request: none. `main` does not exist.
Upstream reference commit: `4fa38f00ea70917bcb5e467ace4509f5bf44befb`.

## What is missing

1. Passing GitHub Actions for this commit. Read the actual results there.
2. A macOS result from GitHub Actions. For `d1eb174` no machine was available and the job was
   cancelled. Everything else passed. The tests pass on a Mac locally.
3. A base branch `main` and an open pull request into it. Both need the user's permission.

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

## Evidence

All local, on one Mac with an M4 processor, on 2026-12-24. Details and method are in
[VERIFICATION.md](VERIFICATION.md).

| | |
|---|---|
| Unit tests | 33 passed |
| Integration tests | 47 passed |
| Documentation examples | 10 passed |
| Golden parity tests | 138 of 145 match, three of them with an approved deviation applied; 5 more follow E-001; 2 cannot be expressed in the API |
| Generated comparison with the original | 326,018 natively and 326,018 in WebAssembly, no differences |
| Property tests | 1,000 cases passed; they catch all 33 planted faults |
| Fuzzing | 209,114 cases on the final rules, with overflow checks, no failure |
| WebAssembly build | passes, and runs the generated comparison |
| GitHub Actions | `d1eb174`: Linux, Windows, WebAssembly, minimum Rust version and oracle passed; macOS never started. This commit: see Actions |

## Performance summary

12 MB and 1.2 million values, median times:

| | Rust | TypeScript |
|---|---|---|
| Parse and format | 205 ms | 495 ms |
| Repair and format | 227 ms | 564 ms |
| Compare | 134 ms | 126 ms |
| Apply all changes | 60 ms | 72 ms |
| Search for text | 83 ms | 52 ms |
| Search with a regular expression | 141 ms | 37 ms |

Opening a document is more than twice as fast. Comparing is about the same. Search is
slower: 1.6 times for text, and nearly 4 times for this regular expression.

Memory consumption: a parsed document keeps about 250 bytes for each value, 305 MB here.
In WebAssembly, parsing and formatting took 424 MB for 12 MB and 848 MB for 25 MB.

## Known limitations

- Memory is the first thing to improve. In WebAssembly, which cannot pass 4 GB, documents of
  60 MB worked with 1.7 GB.
- By default a document may have 10 million values. Near that, parsing asks for about 3.4 GB.
  An ordinary 64 MB document has fewer, but 25 MB of single digits in one array has more.
- Applying every change need not give the new document exactly: records matched by their
  identifier keep their old order, as in the original.
- Regular expressions are slower than in V8, and stop at a work limit.
- The whole document is read at once, and every edit means parsing again.
- The interface has not been used by a real application yet, so expect it to change.

## Architecture decisions

D-006 to D-012 in [PLAN.md](PLAN.md). In short: this repository holds the library only; a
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

**For the VS Code migration.** Replace one function at a time behind the existing TypeScript
interfaces, starting with parsing and formatting, where the gain is largest. In WebAssembly
12 MB took 230 ms against 495 ms, without copying the result to JavaScript, so measure it in
the extension first. Keep the TypeScript search until that is measured too. The extension
must keep its own checks for the size of compared documents and for its settings.

## Outstanding human decisions

1. Allow a base branch `main`, so that the pull request can be opened. It will not be merged.
2. Confirm the MIT licence.
