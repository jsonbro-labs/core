# Migration handoff

Status: ANALYSING. Active milestone: Phase 1.
Branch: `migration/core-v0`. Setup commit: cdacb2de438d2053c2fe05e167e70e5b8b1ea336; use git log for latest.
Pinned upstream: `4fa38f00ea70917bcb5e467ace4509f5bf44befb`.
Upstream checkout: sibling `../JSONBro`; do not modify tracked source.

Completed: repositories and access inspected, upstream pinned remotely, toolchains
verified, WASM target installed, usage helper live smoke and 30 synthetic tests and 9 independent final probes pass,
charter preserved and concise instructions plus durable docs created.
Phase 0 and independent monitor review approved. Outstanding: source analysis,
oracle, architecture, engine, all required verification, PR. P0-V monitor_verifier completed; analyst A/B/C dispatch is next.
No known engine discrepancies because none implemented.

Uncommitted changes: all Phase 0 files; inspect `git status --short` before committing.
Latest verified tests: VERIFICATION.md. No Rust workspace yet.
Upstream dependencies installed with npm ci --ignore-scripts; baseline Jest running.
Usage: normal at last live reading; cache holds precise readings and UTC/local reset
times at platform cache path described in tools/codex/README.md. Recheck live before
resuming or dispatching; do not infer quota from this qualitative historical note.

Exact next action: dispatch analysts A/B/C after fresh usage, with disjoint report
ownership; lead builds oracle, consolidates source evidence and signs Phase 1.
Analyst briefs and running IDs must be recorded before context compaction.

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
