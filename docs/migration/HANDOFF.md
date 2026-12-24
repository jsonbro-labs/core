# Migration handoff

Status: M1 to M4, all P0 features, implemented and independently reviewed. Branch `migration/core-v0`.
Pushed on 2026-12-24 up to search. Later work may not be: compare with
`origin/migration/core-v0`.
Reference: upstream `4fa38f00ea70917bcb5e467ace4509f5bf44befb`, sibling `../JSONBro`, read-only.

## Decisions that stand

- E-001: every JSON key is ordinary own data. Approved; do not ask again.
- E-002: closing-bracket lines are refused as tree nodes, where the reference answers with a
  wrong path. Approved; do not ask again. See the discrepancy register in PLAN.
- D-006: this repository is the Rust library only. No CLI, TUI, web, desktop or binding crate.
- D-007: events are replayed from the arena and tokens are not retained.
- D-008: a formatted line identifies a tree node; `format` records the line table.
- D-009: typed diff paths; `apply` refuses what would not be JSON.
- D-010: search uses a corrected copy of `regress` in `src/regex`. Approved, with the work
  limit and the limit of 256 nested groups (E-003); do not ask again.
- Other reference quirks are preserved. See the discrepancy register in PLAN.

## Implemented

Tokenizer, recovering parser, escaped-document preparation, repair reports, source spans,
pretty and compact formatting, value projection, byte input, line-delimited records, tree
nodes, paths, copying, folds, graph, comparison, patching, search.

## Known limits

- Node storage is large: about 516 MB of WebAssembly memory for a 21 MB document with 1.3
  million nodes. Measure before optimising; 32-bit indices are the obvious first step.
- The default work limit takes about 1 to 10 s natively and took 6 s for one pattern in
  WebAssembly under Node. A frontend that searches while the user types should pass a smaller `max_work`.
- `main` does not exist. Do not create it, merge, publish, force-push or change settings.

## Exact next action

1. If this work was pushed, read the actual GitHub Actions results and fix any failure.
2. M5 (approved P1 features, or explicit deferral) and M6 follow; see PLAN.

```sh
git status --short --branch
python3 tools/codex/usage.py --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p jsonbro-core --target wasm32-unknown-unknown
cargo build --release --example oracle_wire && node tools/verify/differential.mjs
```
