# JSONBro Core migration plan

## Mission and reference

Faithfully migrate the pure JSONBro engine to Rust and prove parity with an external
Node oracle. Authority: [CHARTER.md](CHARTER.md). Branch: `migration/core-v0`.
Upstream: `https://github.com/LucianCrainic/JSONBro`, `develop`, pinned SHA
`4fa38f00ea70917bcb5e467ace4509f5bf44befb`. Never silently update this reference.

## Current migration status

ANALYSING — Phase 0 signed off by Lead after independent monitor approval;
source analysis and oracle next. No engine implementation or parity claims yet.

## Scope and feature status

Final P0/P1 scope is subject to the Phase 1 review gate. Initial candidates:

| Feature | Priority | Status |
|---|---|---|
| F-PARSE-001 lenient parser/tokens/spans | P0 | todo |
| F-REPAIR-001 repair diagnostics | P0 | todo |
| F-FORMAT-001 formatting/minification | P0 | todo |
| F-SEARCH-001 scoped search | P0 | todo |
| F-TREE-001 tree/path/source queries | P0 | todo |
| F-GRAPH-001 graph model | P0 | todo |
| F-DIFF-001 structural comparison/alignment/budgets | P0 | todo |
| F-PATCH-001 selective application | P0 | todo |
| F-INPUT-001 JSONL/NDJSON | P0 | todo |

Decide history, graph layout, bounded visibility, incremental parsing and streaming
from source evidence. Exclude all production frontends, rendering, themes, editor
integration and packaging. No P0 feature may be dropped without human approval.

## Architecture and public API

Pending source analysis. Evaluate an arena with ordered keys, original lexemes,
explicit JS number semantics, UTF-16 and UTF-8 coordinates, typed errors and bounded
queries. Do not assume serde_json::Value can preserve all required semantics.
Lead designs and commits foundation before feature implementation dispatch.

## Decision log

### D-001 — 2026-12-06 — Lead Architect

Context: repository had no commits and only the user-supplied long AGENTS.md.
Options: expand root instructions or preserve mandate separately.
Decision: preserve the complete mandate verbatim as CHARTER.md and use concise root
instructions linking it. Keep detailed operational evidence in migration docs.
Consequence: no mandate is lost; sessions must read the linked charter on first entry.

### D-002 — 2026-12-06 — Lead Architect

Context: account monitoring must precede agent dispatch and engine work.
Options: app connector only or required standalone App Server helper.
Decision: implement standard-library helper against the installed 0.174.0 schema;
use connector as corroboration, live default, explicit cache fallback only.
Consequences: no inference or credential reads; unknown/invalid usage blocks work.
Numeric snapshots remain outside tracked files, including historical documentation.

## Milestones

| Milestone | State | Exit gate |
|---|---|---|
| Phase 0 setup | verified | monitor tests/live, repositories, toolchains, docs |
| Phase 1 analysis | in-progress | source reports, fidelity questions, oracle, lead approval |
| M0 foundation | todo | reviewed API/workspace/CI/CLI commit |
| M1 parse/repair | todo | parity and independent verification |
| M2 format/input | todo | parity and independent verification |
| M3 model/navigation | todo | parity and independent verification |
| M4 diff/patch | todo | parity and independent verification |
| M5 supporting features | todo | approved P1 or explicit deferral |
| M6 integration | todo | full CHARTER Definition of Done |

## Discrepancy register

None yet; no engine compared. Assign stable IDs with feature ID and A–E classification.

## Open questions

- MIT licence initial assumption awaits human confirmation; implementation need not block.
- Remote target is empty, without `main`: establish a permitted PR base before final delivery;
  do not create a commit directly on main or change repository settings autonomously.
- Final JS fidelity and resource-limit decisions await analysis.

## Iteration log

### 2026-12-06 — Phase 0 initialisation

No agents dispatched. Verified empty private target and authorised push access;
upstream clean on pinned develop SHA (also confirmed remotely). Created migration
branch. Toolchains recorded in VERIFICATION. Installed wasm32-unknown-unknown.
Created usage helper and tests; initial live smoke passed with normal execution mode;
raw normalised readings/reset times are in the external cache (not tracked).
Created durable records, concise AGENTS and preserved charter. Next: finish monitor
validation, independently review it, then dispatch focused analysis with fresh usage.

### 2026-12-06 — Phase 0 independent monitoring review

P0-V dispatched to native `monitor_verifier`, report MONITOR_REVIEW.md. Initial
review reproduced cache override of backend refusals, skipped cleanup on broken
pipe, missing permission authorisation and schema gaps (MON-001..004). Lead fixed
these and added regression tests: 28 pass. Live smoke remains normal; ephemeral
CLI/App backend account-ID comparison returned true without storing IDs. Synthetic
monitor-only CI added (no account access). First setup commit cdacb2d pushed to
origin/migration/core-v0. Final independent recheck pending; no engine dispatched.

### 2026-12-06 — Phase 0 sign-off / Phase 1 start

Independent P0-V final approval: MON-001..004 resolved, 30 tests and 9 final
adversarial probes pass, no failed/skipped. Revised error hierarchy permits cache
only for transport failures; invalid live results invalidate old permission. Exact
live usage remains externally cached, normal state confirmed. Lead inspected fixes
and report, approves monitor gate for macOS/Codex 0.174.0. No Windows helper claim.
Phase 0 complete. Preparing A/B/C analyst briefs; lead owns oracle and integration.
