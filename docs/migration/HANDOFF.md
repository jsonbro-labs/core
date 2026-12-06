# Migration handoff — E-001 decision gate

Status: BLOCKED (defined human semantic escalation, **not usage limited**).
Branch: migration/core-v0. Analysis checkpoint32cdd39; use git log for latest
checkpoint commit (self-reference intentionally avoided). Target initial setup commit
cdacb2de438d2053c2fe05e167e70e5b8b1ea336. Pinned upstream:
4fa38f00ea70917bcb5e467ace4509f5bf44befb, sibling ../JSONBro, tracked source read-only.

## Completed

Phase0 verified: access, toolchains, WASM target installed, standalone monitor,
30 deterministic tests +9 final independent probes, live smoke and CLI/App account
correspondence. Initial setup pushed. Concise AGENTS links preserved full CHARTER.
Phase1: A-01/B-01/C-01 reports reviewed;113 candidate cases. Baseline upstream
714 pass8 skipped,27 suites pass1 skipped. Direct-source oracle12 tests,40 goldens
verified. O-V01 approved limited baseline (initial37 goldens +8 probes).
See ANALYSIS, VERIFICATION, MONITOR_REVIEW and ORACLE_REVIEW for limits/evidence.
No engine functionality, final architecture/public API, Rust workspace or parity yet.

## Human gate / discrepancies

Read ESCALATION.md. Proposed **own JSON properties only**, prototype-sensitive names
ordinary data in parse/value/diff/patch. This intentionally changes source local
prototype projection, inherited-function diffs and global prototype mutation.
**No approval received. Do not silently adopt it or build foundation around it.**
Other quirks (duplicate projections, root comma, identity append/reorder, ordered
shared-anchor patches, JS numeric/path/search quirks) remain reference defaults.
PLAN contains central observation register; no Rust mismatches yet.

## Agents / ownership

All bounded tasks complete: monitor_verifier P0-V and O-V01, analyst_parse A-01,
analyst_model B-01, analyst_diff C-01. No agents running or isolated worktrees.
Reports persist; do not rely on native agent history. No implementer dispatched.
Lead owns oracle/shared config/API/architecture/PLAN. Analysts wrote only own reports
and candidate fixtures. No recursive delegation or upstream writes.

## Usage and repository state

Latest live state normal; exact readings/timestamps/reset times are in external
platform cache described in tools/codex/README.md. Never use this qualitative note
to authorise work. Requery before resuming/dispatch. No auto-resume configured.
Checkpoint files should be committed/pushed; inspect status/log rather than assuming.
No uncommitted human changes expected; original long AGENTS preserved as CHARTER.
GitHub chose migration/core-v0 as initial default after first push to an empty repo;
main does not exist. No settings were changed. Final PR base needs separate explicit
human authorisation; never create main silently, merge or change settings.

## Exact next action

1. Receive explicit E-001 answer. If approved, append accepted deviation/decision,
   preserve original goldens and add approved expectation metadata separately.
2. Read AGENTS/CHARTER, this file and PLAN; inspect status/branch/log/worktrees.
3. Fresh live usage; record RESUMED. Do not restart completed source analysis.
4. Close remaining Phase1 work: integrate113 candidates, comprehensive repair/config
   corpus, JS regex backend/UTF16/binary64/resource design; final API/architecture
   proposal and source-to-node/record/minifier new-capability specs. Lead signs gate.
5. Lead creates/reviews/commits M0 foundation, then dispatches disjoint implementers;
   independent verifier must not be a functionality implementer. Follow milestones.

```sh
git status --short --branch
git log -5 --oneline
git worktree list
python3 tools/codex/usage.py --check
python3 -m unittest discover -s tools/codex -p 'test_*.py' -v
npm ci --prefix tools/oracle --ignore-scripts
npm test --prefix tools/oracle
node tools/oracle/generate.mjs --check
```

Installed CLI supports `codex resume --last` and `codex exec resume --last "Resume
from docs/migration/HANDOFF.md; verify usage first."` Do not launch an independent
reasoning session while one is running. Use AppendixB prompt if starting a new chat.

Remote CI on32cdd39: oracle passed12 tests/40 goldens, monitor failed one test due to
unmocked executable lookup. Lead fixed mock;30 tests pass with PATH empty. New remote
result pending; see VERIFICATION for links. Production monitor unchanged.

Final checkpoint evidence: code7577dc3 has **both GitHub Actions workflows passing**,
monitor30 tests and oracle12 tests/40 goldens; links in VERIFICATION. Previous pending
notes are historical. Latest changes after that code checkpoint are documentation only.
Final live usage normal; no ongoing jobs/agents/background monitor. E-001 human answer
is the immediate next action, not retrying already passed checks.
