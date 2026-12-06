# Migration handoff — usage checkpoint

Status PAUSED_USAGE_LIMIT. Branch migration/core-v0. Last completed M0 commit
e2a5210ca7690bfee91db059c6d04403e6421602; inspect git log for latest M1 checkpoint.
Pinned upstream4fa38f00ea70917bcb5e467ace4509f5bf44befb, sibling ../JSONBro, read-only.

## Approved contract and completed work

E-001 explicitly APPROVED by human2026-12-06: every JSON key is ordinary own data;
no prototype traversal/inherited function/global mutation. Do not ask again. Original
goldens preserved; approved expectations tests/deviations/e001.json. Other reference
quirks preserved. Source/scope gate signed; architecture/API docs and D-004/D-005 apply.
Phase0 verified; corpus113 candidates accounted,145 direct-source goldens,18 oracle
tests. M0 flat arena/types/UTF16/numeric/errors/limits/CLI and actual Linux/macOS/
Windows stable+pinned1.93.1/WASM CI passed. Reports preserve evidence/limitations.

M1-T1 tokenizer implemented; Lead integrated exports/CLI.17 local workspace tests
pass (15 tokenizer,2 text); fmt/clippy warnings denied/WASM/doc pass. Lead parity
232 deterministic cases passed, plus65536-unit BMP JSON spelling. Core has no
recovering parser/formatter/model/search/diff/patch/records implementation yet.
Full M1 is NOT verified. Independent tokenizer review is still required.

## Ownership / agents / limitations

All tasks complete: oracle_corpus A-02, portability_research R-01, tokenizer_impl
M1-T1. No active agents, isolated worktrees or background monitoring. Implementer
wrote tokenizer.rs and TOKENIZER_IMPLEMENTATION.md only. Lead owns exports, CLI,
foundation/shared config/docs. Future independent tokenizer verifier must not be
its implementer. Do not assume agent history survives; read durable reports/code.

R-01 rejects unmodified regress0.12.0:4 no-u gi mismatches, nesting limit differences,
no public runtime fuel, unsafe-feature branch issue. Not integrated. Full regex P0
remains mandatory before M3 sign-off, no silent subset/deviation approved. ryu-js1.0.4
passed2067 sampled binary64 comparisons. Dependency WASM smoke is not core runtime
compatibility proof. No fuzz/benchmark/full parser/complete parity claim.

## Checkpoint / usage / CI

Fresh live readings reached checkpoint range. Stop new agents/features until fresh
usage allows resumption. Exact numerical reading/measurement and UTC/local reset
metadata cached outside repo at platform path in tools/codex/README.md. Never use
historical notes or elapsed reset time to authorise work. No auto-resume configured.

M0 CI links in VERIFICATION all passed. New scanner/parity code will trigger CI on
checkpoint push; report success only from actual new run results. Inspect tracked
status and latest commit before recovery. No unrelated human changes expected.
main still absent; final PR base permission is separate, not covered by E-001.
Never change settings, create main silently, merge, publish, or force-push.

## Exact next action

1. Read AGENTS/CHARTER and PLAN; inspect status/log/worktrees/current commit.
2. Fresh `python3 tools/codex/usage.py --check`; honour0/10/20/30/40. Record RESUMED.
3. Inspect current checkpoint GitHub Actions. If failed, diagnose actual logs.
4. Dispatch one bounded independent M1-T1 verifier when quota permits: actual scanner
   source/typed limits/Unicode/malformed numbers, 232-case parity + adversarial probes.
   Do not assign tokenizer_impl. Correct/reverify discrepancies before scanner signoff.
5. Then Lead specifies parser integration/helpers and dispatches recovering parser
   within API.md ownership, preserving source recovery/predecode/diagnostic order.
   Never claim complete M1 on scanner alone or begin dependent M2 prematurely.

```sh
git status --short --branch
git log -5 --oneline
git worktree list
python3 tools/codex/usage.py --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p jsonbro-core --target wasm32-unknown-unknown
cargo build -p jsonbro-cli
node tools/verify/tokenizer.mjs
```

Supported CLI recovery: codex resume --last, or codex exec resume --last with
AppendixB prompt. Do not launch independent reasoning sessions while one is running.
