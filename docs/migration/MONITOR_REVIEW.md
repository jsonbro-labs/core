# Independent usage monitor review

Task: P0-V. Role: independent verifier. Date: 2026-12-06.
Reviewer did not implement or modify the monitor. Scope: `tools/codex/usage.py`,
its tests/README, root instructions and CHARTER Section 11/Appendix A.

## Disposition

Phase 0 monitoring gate is **not yet approved**. The normal live path has evidence,
but adversarial checks reproduced backend-error fallback and cleanup defects.
Fix the findings below and obtain independent re-verification before sign-off.
No engine functionality, parity, fuzzing, performance or CI is being evaluated here.

## Work and evidence

- Read the required instructions and implementation directly.
- Generated installed Codex 0.174.0 JSON schemas in an automatically removed temporary
  directory using `codex app-server generate-json-schema --out ...` (exit 0).
- Confirmed required `clientInfo`, expected rate-limit fields, nullable durations/reset
  timestamps, integer window numeric fields, and backend permission semantics.
- Ran `python3 -m unittest discover -s tools/codex -p 'test_*.py' -v`:
  **22 passed, 0 failed, 0 skipped**.
- Ran ten independent, deterministic adversarial/control probes through ephemeral
  Python heredocs: **3 passed, 7 failed the stated safety/schema expectation**.
  These are review probes, not committed unit tests or an additional passing suite.
- Two passing probes used actual Python subprocesses speaking mocked stdio protocol:
  normal query and timeout both terminated/reaped their child. The third confirmed
  explicit stop signals are respected in the ordinary normalisation path.
- No inference requests, authentication-file reads, account changes, live quota
  changes or extra live account queries. Parent supplied the already verified live
  smoke evidence. No numeric account snapshots or identifiers recorded here.

## Findings and proposed corrections

### MON-001 — High — cached normal result overrides a live rate-limit error

Locations: `receive` error branch (original lines 134–136), `main` fallback
(original lines 224–232).

Reproduction: feed `receive` the synthetic envelope
`{"id":2,"error":{"code":429,"message":"rate limit reached"}}`; run `main`
with `--check --allow-cache` and a fresh synthetic low-consumption cache. Observed
exit **0** and action **normal**. `receive` reduces every backend error to the same
MonitorError, then `main` accepts cached permission regardless of live error type.
This violates CHARTER 11.2/11.15 when the backend explicitly reports a reached limit.

Proposed fix: preserve a sanitised error classification (not raw backend messages).
A reached-limit/spending-control denial must block fallback and return stop or
unavailable. The simplest conservative policy is no cache fallback after any backend
JSON-RPC error; reserve temporary cache fallback for transport unavailability.
Add a regression test covering the entire `main --check --allow-cache` route.

### MON-002 — High — broken stdin close skips process cleanup

Location: `query` finally block (original lines 160–169).

Reproduction: mocked Popen with successful protocol responses and
`proc.stdin.close.side_effect = BrokenPipeError()`. Observed neither `terminate`
nor `wait` called. A buffered pipe can report a broken pipe while closing after a
child has closed stdin. The cleanup contract cannot depend on successful pipe close.
Normal and timeout subprocess paths pass; this exceptional path does not.

Proposed fix: nested try/finally or protected close operations ensuring termination,
kill fallback and wait/reaping occur even when closing stdin/stdout or signalling
raises. Add deterministic process-wrapper tests for broken pipe, early exit, normal
success and timeout. Preserve the original query error where appropriate.

### MON-003 — High — unavailable backend permission becomes normal authorisation

Location: `normalize` (original lines 61–63).

Installed schema description of `ordinaryUsageAllowed` states:
“Null means unavailable; clients must not infer recovery from percentages or reset
times.” A synthetic response with `ordinaryUsageAllowed: null` and low percentage
currently returns **normal**. Missing values take the same path. The current backend
reading reportedly supplied true, so this is not evidence that the actual account is
blocked; it is an unsafe unavailable/recovery path.

Proposed fix: distinguish true, false and unavailable. For this installed protocol,
require affirmative backend permission before authorising ordinary work; false is a
stop, null is unavailable. If supporting older protocols without the field, explicitly
version and document that compatibility policy, and never let a null value clear a
previous backend prohibition. Add null/absent/recovery regression tests.

### MON-004 — Medium — incomplete schema and typed-failure validation

Locations: `number`, `normalize` bucket identification and `receive` ID matching.
Four independent probes failed:

| Synthetic input | Observed | Required expectation |
|---|---|---|
| `usedPercent: 10.5` | accepted | installed schema requires integer |
| `usedPercent: 10**400` | uncaught OverflowError | typed invalid response / exit 40 |
| legacy `limitId: []` | silently treated as legacy | reject malformed nullable string |
| response `id: true` for request ID 1 | accepted (`True == 1`) | boolean is not a valid matching numeric ID |

Proposed fix: validate gate-relevant fields against the generated schema's primitive
and enum requirements. Test integer bounds without first converting unbounded Python
integers to floating point. Validate ID types before comparison, bucket identifiers,
spend limit strings/required fields and reached-type enum. Convert invalid responses
to the documented unavailable state rather than a traceback. No need to add a heavy
schema dependency for this small protocol surface.

## Remaining limitations and open questions

- Active app account/provider correspondence was not independently established by this
  reviewer. The helper uses the default installed client's account/provider and drops
  identifiers before caching, as required for privacy. Lead should corroborate scope
  through supported APIs without storing IDs; do not assume matching percentages
  prove identity. Cached fallback also needs a documented same-account precondition.
- No Windows runtime test was performed. Python selector registration of anonymous
  subprocess pipes is platform dependent. The current verified host is macOS; avoid
  claiming this helper is portable to every host without a separate check.
- Existing tests cover the requested basic scenarios but currently exercise backend
  error receipt alone, not backend-error plus cache policy or query cleanup failure.
- This review does not certify future protocol revisions or universal resource safety.

## Reporting and next action

Only file created by reviewer: `docs/migration/MONITOR_REVIEW.md`.
No shared implementation/configuration files changed; no commits, pushes or delegation.
Technical decisions remain with Lead Architect. Recommendation: resolve MON-001 through
MON-004, add the reproduced cases to deterministic tests, then request bounded independent
re-verification and repeat the authorised live smoke. Preserve this report as historical
evidence; record fixes and re-verification in an appended section.

## Re-verification 1 — 2026-12-06

Lead changed `usage.py` and added four regression tests. Reviewer inspected the actual
working diff and reran the suite: **26 passed, 0 failed, 0 skipped**.
Independent rerun of the seven original failing probes: **4 passed, 3 still failed**.

- MON-001 reproduced route now returns stop/exit 30 with no cached fallback; generic
  BackendError likewise blocks fallback. Resolved for the reviewed cases.
- MON-002 broken-stdin-close probe now reaches wait/reaping. Resolved for the reviewed
  case. Normal/timeout child cleanup had already passed the initial independent checks.
- MON-003 null permission now raises BackendError and cannot invoke cache fallback.
  Resolved for the installed protocol policy. Missing permission also fails closed.
- MON-004 non-integer percentage now rejected, but three probes still fail: huge integer
  raises OverflowError before bounds comparison; empty-list limitId is accepted via
  falsy fallback; boolean response ID still matches integer request ID 1.

Phase 0 monitoring approval remains pending MON-004 completion. Recommended small
corrections: compare integer bounds without math.isfinite conversion, validate limitId
before fallback, and reject boolean/invalid ID primitives before request matching.
Lead notified directly. Reviewer retains report-only ownership.

## Re-verification 2 — 2026-12-06

Lead added strict integer bounds, bucket identifier validation, strict response-ID
matching and individual-limit string/time validation. Suite independently rerun:
**28 passed, 0 failed, 0 skipped**. Huge-integer and malformed bucket-ID reproductions
now raise MonitorError; strict boolean-ID regression passes. Lead additionally reports
a supported CLI/app account ID comparison performed ephemerally with only a boolean
result printed; reviewer did not repeat or store those identifiers.

Two focused probes still block approval:

1. `rateLimitReachedType: []` raises uncaught TypeError during set membership.
   MON-004 needs a string primitive check before checking the reached-type enum.
2. A received result with `ordinaryUsageAllowed: false` plus malformed
   `primary.usedPercent: "invalid"`, combined with a fresh synthetic low cache and
   `--check --allow-cache`, returns normal/exit 0. This reopens MON-001 for mixed
   denial/invalid-result payloads: known backend denials must dominate validation.
   Prefer permitting cache fallback only for transport failures, never after any
   backend result/refusal was received; alternatively pre-scan known stop signals
   before parsing unrelated fields. Do not lose explicit denial inside MonitorError.

Lead notified with exact inputs and proposed corrections. No implementation edits
made by reviewer. Original review and earlier results remain historical evidence.

## Final bounded re-verification — 2026-12-06

**Current disposition: approved for the Phase 0 monitoring gate on the verified
macOS/Codex 0.174.0 environment. Initial dispositions above are historical.**

Reviewer inspected the final working diff and reran the deterministic suite:
**30 passed, 0 failed, 0 skipped**. Nine independent focused probes now pass:
null permission, non-integer percentage, huge integer, invalid bucket identifier,
unhashable reached signal, boolean response ID, broken-pipe cleanup, explicit refusal
plus malformed percentage, and RPC rate-limit refusal with cache enabled.
For both refusal routes, observed exit 30, no fallback call, and cache invalidation.
All probes mocked cache paths; no live account cache was removed by these experiments.

MON-001 through MON-004 are resolved for the reproduced cases. The revised strategy
whitelists TransportError for optional cached fallback; schema/backend failures clear
the previous cache and cannot authorise work. Explicit backend refusal is detected
before unrelated malformed fields; reached-type primitives are guarded before enum
membership. Reviewed normal/timeout subprocess cleanup and original report limitations
remain as recorded above. This is finite test evidence, not proof for every future
protocol change or host.

Lead reports fresh successful live smoke and a positive ephemeral app/CLI account
comparison. This review did not make another live request or independently repeat
identity comparison. No outstanding technical question blocks the Phase 0 monitor gate.
Recommended next action: lead review/integrate the corrections and this report, then
continue Phase 1 analysis with a fresh usage check before every dispatch.
