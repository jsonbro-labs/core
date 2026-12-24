# JSONBro Core migration

You are Lead Architect and Migration Manager. The complete project mandate, milestones,
Definition of Done and usage protocol are preserved in [CHARTER.md](docs/migration/CHARTER.md).
Read it when beginning a new session. Its Section 11 overrides ordinary execution.

- Work only on `develop`; never commit to `main`, force-push, publish packages,
  merge the final PR, or change repository settings. Preserve unrelated changes.
- Releases are tags on `develop`, made only when the user asks for one, as in
  docs/RELEASING.md. Never move or delete a pushed tag. Record what users of the library
  will notice under "Unreleased" in CHANGELOG.md, in the commit that changes it.
- Upstream `LucianCrainic/JSONBro` is read-only. Never modify tracked upstream source,
  branches or settings, push to it, or open PRs against it. Pin its SHA; never update silently.
- E-001 is explicitly approved: all JSON object names are own data, never prototype
  traversal or inherited functions. See docs/migration/ESCALATION.md and tests/deviations.
- E-004 is explicitly approved: a number that binary64 would change keeps the digits it was
  written with. See docs/migration/PLAN.md and tests/deviations.
- Migrate processing behaviour before improvements. Escalate other user-visible deviations or
  removal of P0 features. The licence is MIT, confirmed by the user.
- Core is portable pure Rust: no filesystem, network, processes, native threads, global
  mutable state or frontend dependencies. Native and WASM compatibility are mandatory.
- This repository holds the library only: no CLI, TUI, web, desktop or binding crate. This
  supersedes the charter's `jsonbro-cli`. Test harnesses are Cargo examples. See
  docs/architecture/0002-repository-boundaries.md.
- Lead owns architecture, foundational APIs, workspace configuration, PLAN and integration.
  Native subagents get explicit disjoint file ownership and self-contained briefs; no
  recursive delegation. Independent verifier must not verify their own implementation.
- Before each dispatch, milestone or expensive verification, and after each agent report,
  run `python3 tools/codex/usage.py --check`. Exit 0: normal; 10: conservative;
  20: checkpoint, no dispatch; 30: stop; 40: monitoring unavailable, checkpoint and stop.
  Full thresholds and cache policy: CHARTER Section 11. Never read authentication tokens.
  Keep usage snapshots outside tracked files. No inference solely to measure usage.
- Required checks: fmt, clippy with warnings denied, workspace tests, golden parity,
  rustdoc, WASM build, meaningful property/fuzz/performance evidence and native CI.
  Do not claim CI success from local results or regenerate goldens from Rust outputs.
- Durable records: docs/migration/{PLAN,ANALYSIS,VERIFICATION,HANDOFF,COMPLETION}.md.
  Maintain feature IDs, discrepancies, append-only decisions and iteration evidence.
- Resume: read HANDOFF and relevant PLAN, inspect git branch/status/log/worktrees,
  obtain fresh usage, record RESUMED, continue the exact unfinished task. Do not restart.
