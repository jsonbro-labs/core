# D-006 — Repository boundaries

Owner: Lead Architect. Date: 2026-12-24. Status: the library-only rule was decided by the
human. The web and desktop section is a recommendation and has not been approved.

## Decision

`jsonbro-labs/core` contains the portable Rust library and the tooling that verifies it.
Every application lives in its own repository and depends on the library:

| Repository | Contents | Uses the core as |
|---|---|---|
| `jsonbro-labs/core` | `jsonbro-core`, oracle, parity checks | |
| `LucianCrainic/JSONBro` (exists) | VS Code extension | WebAssembly |
| `jsonbro-labs/tui` (to create) | Terminal application | Rust dependency |
| Web and desktop app (to decide) | See below | WebAssembly, or Rust in a desktop shell |

The `jsonbro-cli` crate is removed. It was a verification adapter, not a terminal UI, so
there was no TUI code to move. Its job is now done by `examples/oracle_wire.rs` and
`tests/golden.rs`. Dependents never build either of them.

## Web and desktop: findings

The core was compiled to `wasm32-unknown-unknown` and run in Node 24 on an Apple silicon
Mac, on 2026-12-24. Best of five runs, parse plus format, 100,000 generated records.
The WebAssembly time includes copying the text in, but not decoding the result.

| Input | TypeScript engine | Rust, WebAssembly | Rust, native |
|---|---|---|---|
| 21.4 M characters, valid JSON | 483 ms | 205 ms | 149 ms |
| The same records as Python-style text | 495 ms | 389 ms | 294 ms |

- The module is 120 KB (62 KB with gzip) and has no imports, so it runs in any browser,
  a web worker, the extension's webview or a desktop webview without changes.
- WebAssembly memory reached 516 MB for the valid document and 700 MB for the other. A
  32-bit module cannot exceed 4 GB. This is the practical limit on document size in a
  browser, and node storage is the first thing to reduce.
- This is one synthetic data shape on one machine. It shows the approach works; it is not
  a performance claim for the product.

## Web and desktop: recommendation

Build one static web app that runs the core in a web worker, then wrap the same app with
Tauri if a desktop version is wanted. Documents never leave the user's machine, so there is
no server to run. One interface serves both, and Tauri can call the native core for
documents that are too large for WebAssembly.

The extension and the web app need the same JavaScript bindings. Those belong in one small
shared package rather than in this repository or copied into both applications.

Start after tree queries and search exist in the core. Before that, the app could format
and repair but could not show the tree.
