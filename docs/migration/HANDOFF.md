# Migration handoff

Status: every P0 feature is implemented and independently reviewed, the P1 features are
postponed by the user, and final integration (M6) is done locally. Delivery remains.
Branch `develop`, which continues `migration/core-v0`. Compare with `origin/develop` for what
is pushed.
Reference: upstream `4fa38f00ea70917bcb5e467ace4509f5bf44befb`, sibling `../JSONBro`, read-only.

Results and recommendations: [COMPLETION.md](COMPLETION.md). Evidence:
[VERIFICATION.md](VERIFICATION.md).

## Decisions that stand

- E-001: every JSON key is ordinary own data. Approved; do not ask again.
- E-002: closing-bracket lines are refused as tree nodes, where the reference answers with a
  wrong path. Approved; do not ask again. See the discrepancy register in PLAN.
- E-003 and D-010: search uses a corrected copy of `regress` in `src/regex`, with a work
  limit and a limit of 256 nested groups. Approved; do not ask again.
- E-004: numbers that binary64 would change keep their digits. Approved; do not ask again.
- History, incremental and streaming parsing, and node identity across edits are postponed
  by the user (2026-12-24). Do not start them without being asked.
- D-006: this repository is the Rust library only. No CLI, TUI, web, desktop or binding crate.
- D-007: events are replayed from the arena and tokens are not retained.
- D-008: a formatted line identifies a tree node; `format` records the line table.
- D-009: typed diff paths; `apply` refuses what would not be JSON.
- D-011: default limits fit ordinary documents of the largest input size.
- D-012: rules and a fuzzer of our own instead of proptest and cargo-fuzz.
- The licence is MIT. Confirmed by the user (2026-12-24); do not ask again.
- Other reference quirks are preserved. See the discrepancy register in PLAN.

## Rules for delivery

The [pull request](https://github.com/jsonbro-labs/core/pull/1) into `main` is open. `main` holds only
the first commit, `cdacb2d`, and the user allowed its creation. Do not commit to it, merge,
publish, force-push or change settings. Commit and push when the user asks.

## Exact next action

1. Read the actual GitHub Actions results for the last pushed commit and fix any failure.
   The macOS job last passed on `bededf0` and has not started since, so its result is still
   needed.
2. Then complete COMPLETION.md and mark the migration complete.

```sh
git status --short --branch
python3 tools/codex/usage.py --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p jsonbro-core --target wasm32-unknown-unknown
cargo build --release --example oracle_wire && node tools/verify/differential.mjs
```
