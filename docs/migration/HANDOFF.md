# Migration handoff — resumed implementation

Status IMPLEMENTING. Branch migration/core-v0; pre-foundation checkpoint08f9c17.
Use git log for latest. Pinned upstream4fa38f00ea70917bcb5e467ace4509f5bf44befb,
sibling ../JSONBro, tracked source read-only.

E-001 explicitly APPROVED by human2026-12-06: own JSON properties only, every key
ordinary data; no prototypes/inherited functions. Do not ask again. Original oracle
goldens preserved; approved expectations tests/deviations/e001.json. Other quirks
remain reference defaults. Source/scope gate signed in ANALYSIS; D-004/D-005 selected.

Completed: Phase0 monitor verified30 tests+9 independent probes; initial source
reports; A-02 accounts113 candidates,145 direct source goldens,18 oracle tests;
R-01 numeric/WASM/regex probes. Lead foundation types/text/source/document/value,
CLI quote skeleton and native/MSRV/WASM CI passes local fmt/clippy/tests2/wasm/doc.
No parser yet; foundation review/commit before feature agents. Source gates verified,
M0 validation in progress. No Rust parser/format/model/diff parity claimed.

Agents A-02 oracle_corpus and R-01 portability_research completed; no source feature
implementer yet. Reports CORPUS_REPORT and PORTABILITY_RESEARCH durable. Lead owns
lib/workspace/foundational APIs/shared docs/config. Next bounded task: M1 scanner only
under API.md contract; implementer owns tokenizer.rs+tests, Lead integrates exports.
Independent verifier must not implement tokenizer.

Important implementation issue: regress0.12.0 has4 proven no-u gi mismatches (long-s,
dotless-i/ASCII classes), rejects300-group pattern Node accepts, lacks public fuel.
It is NOT integrated and search remains P0. Correct/verify backend before M3 sign-off;
no silent regex subset approved. ryu-js1.0.4 matches2067 sampled binary64 spellings.
Actual dependency WASM smoke is not core runtime evidence. Root-comma/duplicates/
identity reorder/ordered patches remain compatibility behaviour.

Fresh usage normal at last check; exact values/reset metadata outside repository in
platform cache described tools/codex/README.md. Recheck before any dispatch/milestone.
No auto-resume. main still absent; final PR base permission separate and not granted
by E-001. Never change settings/merge/create main silently.

Resume: inspect branch/status/log/worktrees, obtain fresh usage, record RESUMED,
continue exact unfinished task. Do not restart source analysis or seek E-001 approval.
Commands: python3 tools/codex/usage.py --check; cargo test --workspace;
cargo clippy --workspace --all-targets -- -D warnings;
cargo build -p jsonbro-core --target wasm32-unknown-unknown;
node tools/oracle/candidates.mjs --check; node tools/oracle/generate.mjs --check.
