# JSONBro Core migration plan

## Mission and reference

Faithfully migrate the pure JSONBro engine to Rust and prove parity with an external
Node oracle. Authority: [CHARTER.md](CHARTER.md). Branch: `migration/core-v0`.
Upstream: `https://github.com/LucianCrainic/JSONBro`, `develop`, pinned SHA
`4fa38f00ea70917bcb5e467ace4509f5bf44befb`. Never silently update this reference.

## Current migration status

M0 to M4, all P0 features, are implemented and independently reviewed. The user postponed
the three P1 features of M5 on 2026-12-24. M6 is done locally: what remains is delivery,
listed in [COMPLETION.md](COMPLETION.md).

## Scope and feature status

The scope is consolidated in ANALYSIS.md. No P0 feature is dropped:

| Feature | Priority | Status |
|---|---|---|
| F-PARSE-001 lenient parser/tokens/spans | P0 | verified locally |
| F-REPAIR-001 repair diagnostics | P0 | verified locally |
| F-FORMAT-001 formatting/minification | P0 | verified locally |
| F-SEARCH-001 scoped search | P0 | verified locally |
| F-TREE-001 tree/path/source queries | P0 | verified locally |
| F-GRAPH-001 graph model | P0 | verified locally |
| F-DIFF-001 structural comparison/alignment/budgets | P0 | verified locally |
| F-PATCH-001 selective application | P0 | verified locally |
| F-INPUT-001 JSONL/NDJSON | P0 | verified locally |
| History: undo states, retention, pinning | P1 | postponed by the user, 2026-12-24 |
| Incremental and streaming parsing | P1 | postponed by the user, 2026-12-24 |
| Node identity across edits | P1 | postponed by the user, 2026-12-24 |
| Legacy revert adapter (`revertDiff`) | P1 | deferred in the analysis; the extension never uses it |

Lead scope: bounded folds/windows and graph topology P0; history,
legacy revert, incremental/streaming parse and cross-edit IDs P1 deferred. Geometry Out.
Compact minification, explicit JSONL records and original-node spans are mandated new
capabilities without existing upstream oracle targets; reference defaults stay separate. Exclude all production frontends, rendering, themes, editor
integration and packaging. No P0 feature may be dropped without human approval.

## Architecture and public API

An arena keeps every node as written, with its source span; a separate projection gives
values as JavaScript reads them. Text and positions are UTF-16 units, errors are typed and
every operation has limits. See `docs/architecture/0001-engine-design.md` and `API.md`.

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

### D-003 — 2026-12-06 — Lead Architect

Context: goldens must come from pinned source and preserve JS values; unsafe prototype
cases contaminate shared processes. Options: extracted reimplementation/shared-process
batch versus direct imports/per-fixture child. Decision: direct esbuild imports,
clean SHA gate, typed UTF-16/number/prototype wire, one Node process per request.
Consequences: small fixture runtime overhead, no copied reference implementation,
no geometry parity, explicit unsupported operations. Independent review approves only
the tested corpus, not exhaustive oracle fidelity. No core architecture decided here.

### D-004 — 2026-12-06 — Lead Architect; human-approved semantic exception

Context: inherited/prototype JS behaviour violates pure portable JSON data semantics.
Options: emulate prototypes/functions or treat own JSON properties as data only.
Decision: own properties only; all names including __proto__/constructor/prototype/
toString are data. User explicitly approved E-001 in this chat on2026-12-06.
Consequences: parse retains __proto__ as data, diff/patch never traverse inherited
properties or expose functions/global mutation. Other compatibility quirks preserved.
Original goldens immutable; separately label approved Rust expectations. This entry
supersedes earlier pending E-001 notes; it does not authorise unrelated deviations.

### D-005 — 2026-12-06 — Lead Architect

Context/options/decision/tradeoffs: docs/architecture/0001-engine-design.md and API.md.
Selected flat ordered occurrence arena, separate own-value projection, UTF16 strings,
f64/ryu-js1.0.4 and typed resource errors; no recursive value/drop or global cache.
MSRV1.93 with1.93.1 CI plus stable. Unmodified regress rejected from dependency
integration; its four no-u gi mismatches are mandatory implementation work before
F-SEARCH/M3 approval, not a sanctioned source deviation. Source semantics are known.
Consequences: dual projections cost memory; measure before optimisation. Original-node
spans/record/minify are explicit new mandated contracts without fake reference parity.

### D-006 — 2026-12-24 — Human decision, recorded by Lead

Context: the workspace contained `jsonbro-cli` beside the library.
Decision: this repository holds the Rust library only. The extension, the terminal UI and
any web or desktop app live in separate repositories. Supersedes charter sections 1.2, 6.2
and 6.10 where they allow a CLI; the charter text itself stays unedited.
Consequences: the oracle adapter became a Cargo example and a golden test. The web and
desktop recommendation in docs/architecture/0002-repository-boundaries.md is not approved.

### D-007 — 2026-12-24 — Lead Architect

Context: the design stored events and tokens in every Document, and defaulted to 100,000
repairs. Decision: replay events from the arena, do not retain tokens, and default to
2,000,000 repairs. Reasons: parser events always form a well-nested forest, so storing them
duplicates the arena; no consumer needs retained tokens; the old default rejected
Python-style documents of 1-2 MB that the reference accepts.
Also: `Limits.max_output_units` is removed because nothing read it. The limit lives in
FormatOptions. Node and repair limits are cumulative across records.

### D-008 — 2026-12-24 — Lead Architect

Context: tree queries need per-line facts that the reference records while printing.
Options: derive lines from the arena on demand, or record them while formatting.
Decision: `format` records one entry per line; `minify` records none. A FormattedDocument
does not borrow the Document, and each view owns a `Folds` that shares the line table.
Consequences: 48 bytes per line beyond the text on 64-bit targets, about twice the
reference's columns. Formatted output is capped at `u32::MAX` units. English summaries such as
"3 items" belong to frontends. A line that is missing or only closes a bracket is a typed
error for node, path and copy queries; that visible difference is E-002, approved by the
user on 2026-12-24.

### D-009 — 2026-12-24 — Lead Architect

Context: the reference compares canonical strings, describes a path with two parallel lists,
and patches JavaScript objects in place.
Decisions:
- Equality is one class number per distinct value, so equal parts are skipped at any depth.
- A path is a list of `PathSegment`, a name or a position. Names are shared between changes.
- `apply` finds every array before changing any, which makes the reference's ordering by
  depth unnecessary. `Value::to_document` leads from a patched value back to text.
- A change that would leave something that is not JSON is `InvalidPatch`. The reference
  throws or keeps the broken state. The verifier could not reach this from the extension's
  code paths, so it is a rule for hand-made changes, not a visible deviation.
- `DiffOptions.max_document_units` is removed because nothing read it. The extension
  measures trimmed text, so a frontend that wants that check must do it itself.
- `max_path_segments` is new, 16 million by default. Deep artificial documents can reach it
  where the reference succeeds; no list the extension can display does.
Not ported: `revertDiff` and the initial path of `compareJson`, which the extension never
uses. Frontends must turn a negative, fractional or NaN alignment budget into a valid one.

### D-010 — 2026-12-24 — Human decision on the engine, recorded by Lead

Context: search needs JavaScript's regular expressions on UTF-16 text, able to stop. The
study is in `search-engine/STUDY.md`.
Decision: a trimmed, corrected copy of `regress` 0.12.0 in `src/regex`, with a work limit and
at most 256 nested groups. The user approved the copy and both limits.
What was built is more than a trim. The parser writes instructions directly, without a
syntax tree or an optimiser, and follows V8's order of checks and error reasons. The matcher
records every change on one stack and undoes it when it goes back, which is what `regress`
lacked. About 1,500 lines besides the name tables and tests. No dependency was added.
Consequences: the copy is ours to maintain, and fixes in `regress` do not arrive by
themselves. `LICENSE-regress` stays with it. Letters follow the Rust toolchain's Unicode
version, names follow the tables in `names.rs`. Plain text has its own linear search.

### D-011 — 2026-12-24 — Lead Architect

Context: the benchmark showed that an ordinary 25 MB file has about 2.5 million nodes. The
default limit of 2 million refused it, although the reference accepts it.
Decision: default to 10,000,000 nodes and 40,000,000 tokens. Text up to the input limit
passes if it has about 7 units or more for each value. Text with more and shorter values is
refused, such as 25 MB of single digits in one array.
Consequences: the defaults allow more memory. In the final review, parsing asked for about
3.4 GB at once at the node limit, with names and strings on top. Where that is too much, for example in a browser tab, set lower limits.

### D-012 — 2026-12-24 — Lead Architect

Context: the charter asks for proptest, cargo-fuzz and Criterion, or equivalents.
Decision: one set of rules in `tests/support/properties.rs`, run on fixed cases by
`cargo test` and for any length of time by `examples/fuzz.rs`, and a benchmark in
`examples/bench.rs`. Reasons: no new dependency, no nightly compiler, and the same rules in
both places. A failing case is repeated by its number.
Consequences: the fuzzer is not guided by coverage, and failing cases are not shrunk.

### D-013 — 2026-12-24 — Lead Architect

Context: a frontend in WebAssembly needed more than twice the memory of the reference, most
of it for nodes: a name of its own each, 64-bit links, and a list that is copied to grow.
Decision: links and offsets take 32 bits, each distinct name is stored once, a container's
first child always follows it, and nodes live in blocks of 4,096. `JsString` keeps no spare
room. `parse_string` takes the text over instead of copying it, and `into_text` gives the
lines back. Formatting reserves its output from the shape of the document.
Consequences: records of 12 values keep 28% of the memory they did, and most shapes parse at
the same speed or faster. Others gain less memory: half or more remains where every name is
different or the text is one long string. Documents whose names never repeat take about 1.3
times as long to parse and 1.4 to 2.3 times in `Value::to_document`. A document
ends at `u32::MAX - 1` units whatever the limits say. Node numbers of `Value::to_document`
now follow the document's order; they were never stable.

### D-014 — 2026-12-24 — Lead Architect

Context: the extension parses large files in a worker and shows them in the panel. The two
share no memory, so a formatted document has to be handed over without parsing it again.
Decision: `rows` gives each line as ten numbers and `from_rows` rebuilds the document from
them and the text. The numbers' meaning is private, so both sides must be the same version.
Rows are accepted only if they nest exactly as formatting nests lines and lie within the
text, because a reader follows links between lines and must neither panic nor loop. Checking
each line on its own was not enough: folds that crossed made a graph grow without end.
Consequences: a transport format is now public, though not a stable one.

### D-015 — 2026-12-24 — Lead Architect

Context: E-004 needs numbers that binary64 would change.
Decision: `Scalar::LongNumber` holds the JSON spelling of such a number, and only of such a
number; every other stays `Scalar::Number`. So no value has two representations, most
documents have none of the new kind, and a node takes no more memory. Two long numbers are
equal by value, except that exponents of more than 18 digits are compared as spelled. Up to
15 digits survive binary64, so such numbers are not checked.
Consequences: numbers of 16 or more digits, such as precise coordinates, take about 25%
longer to parse. An application that matches on `Scalar` has one more case. One that hands
values to JavaScript as JSON must send long numbers as text, or `JSON.parse` rounds them.

### D-016 — 2026-12-25 — Human decision on releases, recorded by an agent

Context: applications pinned a commit of the core, which says nothing about what changed.
Decision: the core is released with version numbers, beginning at 0.1.0, and applications
name the version. A release is a tag that a workflow checks and publishes on GitHub. The
crate may go to crates.io later, which this does not decide.
Consequences: a change that users of the library notice needs a line in CHANGELOG.md, and one
that breaks their code needs a new middle number. The steps are in docs/RELEASING.md.

## Milestones

| Milestone | State | Exit gate |
|---|---|---|
| Phase 0 setup | verified | monitor tests/live, repositories, toolchains, docs |
| Phase 1 analysis | verified | source reports, fidelity questions, oracle, lead approval |
| M0 foundation | verified | reviewed API/workspace/CI/CLI commit |
| M1 parse/repair | verified | parity and independent verification |
| M2 format/input | verified | parity and independent verification |
| M3 model/navigation | verified | parity and independent verification |
| M4 diff/patch | verified | parity and independent verification |
| M5 supporting features | postponed by the user | approved P1 or explicit deferral |
| M6 integration | verified locally; delivery open | full CHARTER Definition of Done |

## Discrepancy register

Source observations, not Rust parity failures. E-001, E-002 and E-004 are approved, and the two limits of E-003; all other source quirks remain preserved.

| ID | Features / class | Evidence and disposition |
|---|---|---|
| E-001 | PARSE/DIFF/PATCH / D | APPROVED own-property data semantics; original prototype behaviours retained only in oracle evidence; ESCALATION.md and direct goldens. |
| E-002 | TREE / D | APPROVED by the user on 2026-12-24. Node, path and copy queries refuse closing-bracket lines. In the reference UI a search for `]` selects such a line, and Copy path then gives a wrong path: for `{"a":{"b":[[1],2]}}` it gives `$.a.b[1]` for the end of `b[0]`. Frontends should use the closer's `Line::parent`. |
| E-003 | SEARCH / D | APPROVED by the user on 2026-12-24: a regular expression fails with a `Work` limit where the extension freezes, and more than 256 nested groups fail with a `Depth` limit. The rest was reported to the user, not decided separately: (a) at most 8,388,608 remembered choices, so `^(a\|b)*$` fails on a line of 1.9 million units, where V8 fails at 4.2 million. Nested groups add to it: with 200 of them, 14,000 units against 41,000; (b) V8 refuses some patterns of 32,768 units or more when they first run, which the reference does not catch, and these work here up to 262,144; (c) V8 is wrong about some groups with flags, such as `(?i:b+)` on `B`, and accepts some repeated group names that the standard forbids, and here the standard holds; (d) letters new in Unicode 17, and `ʕ` beside a sigma; (e) a pattern nested too deeply reports that before a later mistake; (f) V8 rejects some slow patterns without trying them, for example when a line of Latin letters cannot hold a letter the pattern needs. Here they reach the work limit. |
| E-004 | PARSE/FORMAT/DIFF/PATCH / D | APPROVED by the user on 2026-12-24, and confirmed before it was built. A number keeps the digits it was written with wherever printing it as binary64 would give another value, as for long identifiers and `1e400`; the reference rounds it, or replaces it by null. It is corrected only in form where it is not JSON. Numbers are compared by exact value, so `1.0` is still `1`, and `1e400` is `10e399`; only with exponents of more than 18 digits can equal numbers count as different. Property names follow the same rule. See `src/number.rs` and tests/deviations/e004.json. |
| OBS-002 | PARSE/FORMAT/TREE / B | Event order/duplicates differ from ValueSink later-wins/integer-key enumeration; preserve dual projection. |
| OBS-003 | PARSE/FORMAT / B | Root comma can concatenate invalid pretty text silently; preserve pending separate approved correction; property preconditions explicit. |
| OBS-004 | DIFF/PATCH / B | Identity reorder ignored, unmatched identity additions append; exact-target roundtrip not universal. Preserve. |
| OBS-005 | PATCH / B | Shared-anchor insertions depend on ordered subset, contrary to broad source comment. Preserve. |
| OBS-006 | REPAIR/TREE / B | UTF-16 offsets mislabeled bytes, predecode spans address decoded input; document coordinate spaces. |
| OBS-007 | INPUT/FORMAT / B | No dedicated record parser/minifier upstream; implement mandated new modes separately, no false oracle coverage. |
| OBS-008 | TREE / B | Long encoded keys lose metadata, deep columns saturate/wrap; preserve supported reference results, typed resource errors, separate approval before correcting visible quirks. |
| OBS-009 | SEARCH / B | Exact cap truncated, JS lowercase expansion/regex semantics; preserved. |

Refer to analyst reports for original local finding IDs, source lines and additional
entry-point/UI-only defects. Classes B resolve assumptions in the specification,
not approval to change behaviour.

## Open questions

None. The user confirmed the MIT licence and allowed `main` as the base of the pull request,
both on 2026-12-24.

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

### 2026-12-06 — Phase 1 analysis and E-001 checkpoint

A-01/B-01/C-01 completed separate reports and113 candidate cases; Lead read all
reports and important source directly. Full upstream baseline714 pass8 skipped.
Focused reports overlap baseline; see VERIFICATION for distinct counts. Lead built
direct-source oracle12 tests;40 goldens generated/checked. O-V01 independently
reviewed original37-golden corpus plus8 probes, approved limited baseline.
Three later fixtures add root-comma and reversed same-anchor observations.
No analysts implemented functionality; no engine API/workspace exists.
Lead proposed own-property semantics for prototype keys in ESCALATION.md, **not
approved**. Defined escalation requires checkpoint before foundation. Usage still
normal; exact numeric reading/reset metadata remains external. Next: human E-001
answer, fresh usage, record decision, close Phase1 fixture/backend/design questions,
then Lead M0 foundation and independent feature verification.

### 2026-12-06 — Checkpoint CI correction

Checkpoint32cdd39 pushed. Oracle CI passed12 tests/40 goldens. Synthetic monitor CI
failed one test due to an unmocked executable lookup, not a usage backend dependency
in CI. Lead mocked executable lookup in cleanup regression;30 tests pass with PATH
empty. Production monitor unchanged. Persist correction and verify new CI before
ending E-001 handoff. No new feature/milestone started.

### 2026-12-06 — CI correction execution follow-up

First edit attempt hit a quoting SyntaxError and subsequent shell commands were not
fail-fast, so8997674 committed premature documentation only. Lead corrected the actual
test mock in a fail-fast command and verified30/30 with PATH empty. Previous result
is superseded by this observed run; no source monitor change or hidden history rewrite.

### 2026-12-06 — Escalation checkpoint delivered

Actual GitHub Actions at code7577dc3: monitor30 tests passes, oracle12 tests/40 goldens
passes. Upstream clean and pinned; branch pushed, no engine work or PR merged.
Final usage live normal, external cache holds exact metadata. All agents complete.
Persisted full handoff and concrete E-001 proposal. Stop at this defined semantic
escalation; wait for explicit human answer before foundation/API implementation.

### 2026-12-06 — RESUMED, E-001 approved

Verified clean branch08f9c17 and one local worktree, fresh live usage normal.
Recorded explicit approval, resumed Phase1. Dispatched A-02 oracle_corpus with
exclusive oracle/candidate fixture ownership; lead owns architecture/public API.
Next: portable regex/number evidence, complete corpus and source gate, commit M0.

### 2026-12-06 — Phase1 gate and M0 foundation

A-02:113 candidates accounted,145 total direct goldens,18 harness tests pass. Lead
reviewed actual diff/mapping. R-01:37/41 native probe groups pass,4 regex mismatches;
2067 numeric comparisons pass,actual WASM zero-import smoke reproduces regex findings.
Selected ryu-js; regress not integrated. Source/scope gate approved by Lead; search
matching remains full P0 and backend correction is implementation work before M3.
Lead drafted foundation types/text/source/document/value/error/CLI/native+WASM CI.
Initial local2 tests,clippy,WASM build,rustdoc pass; final foundation validation next.
No feature agents until foundation reviewed/committed. Usage normal at last live read.

### 2026-12-06 — M0 verified / bounded M1 tokenizer

Foundatione2a5210 reviewed/committed before feature dispatch. Actual remote CI passed
Rust Linux/macOS/Windows stable fmt/clippy/tests/doc and pinned1.93.1 tests/WASM build;
oracle18 tests/145 goldens and synthetic monitor30 tests also passed. M0 signed.
Fresh usage normal before M1-T1 dispatch, then conservative. One implementer only:
tokenizer_impl owns tokenizer.rs/TOKENIZER_IMPLEMENTATION.md; lead owns exports/CLI.
No parser/format/search work assigned. Next integrate, differential/independent verify,
then checkpoint if usage enters85% preparation. Full M1 remains unverified.

### 2026-12-06 — M1 tokenizer checkpoint

M1-T1 implementer completed tokenizer.rs and report, no independent review claimed.
Lead integrated exports and CLI token/UTF16 wire, inspected scanner sections and
resource behaviour.15 focused tokenizer tests pass; workspace17 pass; fmt/clippy/
WASM build/rustdoc pass locally. Lead differential tool compares232 deterministic
cases against original scanner (fixture inputs+160 malformed UTF16 samples), all
pass; full65536-unit BMP JSON string spelling also matches JS. This is lead evidence,
not the still-required independent scanner verification or complete M1 parity.
Added reproducible parity command to oracle CI; new remote result pending.

Fresh monitor entered checkpoint range; stopped dispatch/feature work, no parser
started. All agents complete. Preserve approved E-001; no new approval required.
Commit/push safe sources/docs. Exact next action after fresh usable quota: independent
M1-T1 source/limit/differential review, then recovering parser implementation. No new
milestone before unresolved P0 findings are closed. No auto-resume configured.

### 2026-12-24 — RESUMED: library-only repository, M1 and M2

Usage gate normal. Removed `jsonbro-cli` (D-006). Implemented the recovering parser,
escaped-document preparation, strict JSON recognition, pretty and compact formatting, value
projection, byte input and line-delimited records. Replaced the 232-case tokenizer check
with a generated differential check over tokenize, parse and format.
An independent verifier reviewed the tokenizer and all new modules: one behavioural
mismatch (written exponents of 655360 or more, cancelled by an equally long mantissa), one
missing aggregate limit for records, and four small contract defects. All six are fixed with
regression tests, and the verifier's own probes were rerun. Evidence in VERIFICATION.

### 2026-12-24 — M3 tree navigation

Added the line table, tree nodes, path lookup both ways, copying and folds, with the 12
tree goldens and four new operations in the differential check. The independent verifier
found no mismatch and no panic in the core. It did find that the differential check
crashed at its default size, which CI uses, and that the Lead's stated reason for refusing
closing-bracket lines was false (E-002). The check now runs in batches and the docs are
corrected. The user then approved E-002 and left search for later.

### 2026-12-24 — M3 graph model

Added `Folds::graph` and `FormattedDocument::depth_that_fits`, with the three graph goldens
and two new operations in the differential check. Positions stay with frontends. The
independent verifier found no mismatch and no panic, and rebuilt the reference's positions
exactly from the output. It found doc comments that were wrong for several roots and a
missing test for that case; both are fixed.

### 2026-12-24 — M4 comparison and patching

Added `compare`, `apply` and `Value::to_document` (D-009), committed as `c97f328`. The
independent verifier found one defect, copied names exhausting memory, which is fixed. Full
evidence is in VERIFICATION.

### 2026-12-24 — Search engine study

The user asked for a study and no search code. Published regress 0.12.0 folds case wrongly
for more characters than R-01 found and can loop for ever. A corrected scratch copy agrees
with Node on nearly everything. Recommendation and evidence: `search-engine/STUDY.md`.

### 2026-12-24 — M3 search

The user approved the recommendation. Added `src/regex` (D-010) and
`FormattedDocument::search`, with the 16 search goldens and generated searches in the
differential check. The independent verifier found no wrong match in about 1.1 million
patterns. It found that references to groups were charged for text they never compared, so
ordinary searches failed at the work limit, and that the differential check hid this by
skipping such cases. Both are fixed, with four smaller findings. Its recheck
confirmed the engine, and found that the corrected check failed on some valid seeds and that
one new test missed its fault; both are fixed. Evidence in VERIFICATION.

### 2026-12-24 — M5 postponed, M6 final integration

The user postponed undo history, incremental parsing and node identity across edits.
Checking the Definition of Done item by item found two gaps. Highlighting tokens, asked for
by the charter, existed only inside search: `FormattedDocument::line_tokens` is now public.
The default limit on nodes refused an ordinary 25 MB file (D-011). Added runnable examples
for every feature, rules for any input with a fuzzer (D-012), a benchmark beside the
reference, and the generated comparison for the WebAssembly build.

The independent verifier found no wrong result, trap or abort. It did find that the rules
missed 13 of its 19 planted faults, that a memory figure in the documentation was too low,
and that the benchmark called requested memory used memory. Its recheck of the fixes found
one new rule that is false for correct code (OBS-004), faults the rules still missed, one
fault that no test caught, and overstatements in these records. All are fixed. Evidence in
VERIFICATION.

### 2026-12-24 — Delivery

The user allowed `main`, created from the first commit `cdacb2d`, and the pull request into
it, which is open and must not be merged by an agent. The user confirmed the MIT licence. GitHub
Actions passed for `1c9fdcf` except macOS, which had no machine. Evidence in VERIFICATION.
