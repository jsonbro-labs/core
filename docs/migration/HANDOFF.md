# Migration handoff

Status: M1 to M4 except search implemented and independently reviewed. Branch `migration/core-v0`.
The work after `bededf0` may not be pushed yet: compare with `origin/migration/core-v0`.
Reference: upstream `4fa38f00ea70917bcb5e467ace4509f5bf44befb`, sibling `../JSONBro`, read-only.

## Decisions that stand

- E-001: every JSON key is ordinary own data. Approved; do not ask again.
- E-002: closing-bracket lines are refused as tree nodes, where the reference answers with a
  wrong path. Approved; do not ask again. See the discrepancy register in PLAN.
- D-006: this repository is the Rust library only. No CLI, TUI, web, desktop or binding crate.
- D-007: events are replayed from the arena and tokens are not retained.
- D-008: a formatted line identifies a tree node; `format` records the line table.
- D-009: typed diff paths; `apply` refuses what would not be JSON.
- Other reference quirks are preserved. See the discrepancy register in PLAN.

## Implemented

Tokenizer, recovering parser, escaped-document preparation, repair reports, source spans,
pretty and compact formatting, value projection, byte input, line-delimited records, tree
nodes, paths, copying, folds, graph, comparison, patching.
Not implemented: search.

## Known limits

- Node storage is large: about 516 MB of WebAssembly memory for a 21 MB document with 1.3
  million nodes. Measure before optimising; 32-bit indices are the obvious first step.
- R-01 rejects unmodified regress 0.12.0. Full JavaScript regex behaviour is required before
  M3 sign-off, and no subset has been approved.
- `main` does not exist. Do not create it, merge, publish, force-push or change settings.

## Exact next action

1. If this work was pushed, read the actual GitHub Actions results and fix any failure.
2. Search is deferred by the user: wait for their go-ahead. It needs a regex backend
   decision before it can start. A search hit can be a closing-bracket line; move it to
   `Line::parent` before asking for a node or path.
3. Search is the last P0 feature. M5 and M6 follow; see PLAN.

```sh
git status --short --branch
python3 tools/codex/usage.py --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p jsonbro-core --target wasm32-unknown-unknown
cargo build --release --example oracle_wire && node tools/verify/differential.mjs
```
