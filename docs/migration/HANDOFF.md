# Migration handoff

Status: INITIALISING. Active milestone: Phase 0.
Branch: `migration/core-v0`. Current commit: unborn (inspect git log after first commit).
Pinned upstream: `4fa38f00ea70917bcb5e467ace4509f5bf44befb`.
Upstream checkout: sibling `../JSONBro`; do not modify tracked source.

Completed: repositories and access inspected, upstream pinned remotely, toolchains
verified, WASM target installed, usage helper live smoke and 22 synthetic tests pass,
charter preserved and concise instructions plus durable docs created.
Outstanding: independent monitor review, complete Phase 0 gate, source analysis,
oracle, architecture, engine, all required verification, PR. No agents running yet.
No known engine discrepancies because none implemented.

Uncommitted changes: all Phase 0 files; inspect `git status --short` before committing.
Latest verified tests: VERIFICATION.md. No Rust workspace yet.
Usage: normal at last live reading; cache holds precise readings and UTC/local reset
times at platform cache path described in tools/codex/README.md. Recheck live before
resuming or dispatching; do not infer quota from this qualitative historical note.

Exact next action: review monitor for protocol/process cleanup/schema gaps, obtain
fresh usage, dispatch a bounded independent monitor review before engine work.
Then analysts with disjoint report ownership; lead consolidates and signs Phase 1.

```sh
git status --short --branch
git log -5 --oneline
git worktree list
python3 tools/codex/usage.py --check
python3 -m unittest discover -s tools/codex -p 'test_*.py' -v
```

Read AGENTS.md, CHARTER.md and PLAN.md. Record RESUMED when continuing a new session.
CLI recovery supported: `codex resume --last` or
`codex exec resume --last "Resume from docs/migration/HANDOFF.md; verify usage first."`
Do not launch a second reasoning session while this one is running.
