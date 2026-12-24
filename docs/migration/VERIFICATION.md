# Verification evidence

## Reference and repository setup — 2026-12-06

- Upstream clean `develop`: `4fa38f00ea70917bcb5e467ace4509f5bf44befb`.
  Remote `ls-remote` agrees. Existing checkout reused and tracked source untouched.
- Target `jsonbro-labs/core` private, no remote refs, push permission confirmed by GitHub.
- Local target initially unborn main, untracked user AGENTS.md only. Switched to
  unborn `migration/core-v0`; no main commits created.

## Toolchains

macOS aarch64. Git 2.50.1; gh 2.97.0; rustc 1.93.1; cargo 1.93.1;
rustfmt 1.8.0; clippy 0.1.93; Node v24.2.0; npm 11.3.0; Python 3.14.2;
Codex CLI 0.174.0. Stable toolchain active. `wasm32-unknown-unknown` installed.
No engine build exists yet; target installation is not runtime compatibility evidence.

## Runtime

Native collaboration spawn/message/wait/interrupt tools available, max three
subagents alongside lead. No nested Codex CLI agents. Full filesystem access and
network enabled; approval policy never. App Server stdio supported and local schemas
generated successfully in a temporary directory. CLI resume/exec resume syntax
confirmed with installed help. No global authentication/configuration changes.
Runtime does not expose a numeric context utilisation gauge; persist state proactively.

## Usage monitor

`python3 -m unittest discover -s tools/codex -p 'test_*.py' -v`: 22 passed,
0 failed, 0 skipped. Synthetic windows, reversed/missing windows, additional buckets,
threshold boundaries, spend controls, privacy filtering, stale cache, malformed RPC,
notifications/response IDs, EOF and timeout covered. Live smoke:
`python3 tools/codex/usage.py --json --check` exited 0 with normal state.
Connector reading corroborates live normal mode. Direct ephemeral comparison of backend
account IDs confirmed CLI/App account correspondence (only the boolean was output). Exact account readings, window
resets and timestamps remain in the external cache; no account IDs stored here.
Independent monitor review pending. No engine tests, parity, fuzzing, benchmarks,
WASM build or GitHub Actions results exist yet.

## Independent monitoring correction iteration

Historical first suite: 22 passing. Independent P0-V report discovered MON-001..004
(see MONITOR_REVIEW.md). Lead corrections: backend errors cannot use cached permission;
explicit backend permission required; broken pipe on stdin close cannot skip child
termination/reaping; integer bounds, bucket identifiers and response-ID types checked.
Current deterministic suite: **28 passed, 0 failed, 0 skipped**. Repeated live smoke
exits 0. No one-shot monitor processes remained in process inventory. Final
independent recheck pending. CI configured for synthetic monitor tests only; no
remote success claimed yet.

## Phase 0 sign-off

P0-V final independent approval: **30 deterministic tests + 9 final adversarial
probes passed, 0 failed, 0 skipped**. MON-001..004 resolved in actual code and
regressions. Scope: macOS/Codex 0.174.0, no Windows helper runtime claim. Lead
reviewed the report and accepted the monitor gate. Live smoke remains successful.

## Untouched upstream baseline

`npm ci --ignore-scripts --no-audit --no-fund` installed locked dependencies only.
`npm test -- --runInBand`: **714 passed, 8 skipped; 27 suites passed, 1 skipped**,
722 total tests, 28 total suites, 6.978 seconds. Upstream tracked files remain clean.
Skipped tests are pre-existing, not migration exclusions. Exact feature coverage is
subject to source analysis. No Rust parity inference from these baseline results.

## Phase 1 source analysis / oracle

All report counts are overlapping upstream reruns, not unique added tests:
A-01:186 Jest tests +20 asserted probes pass/no skips. B-01:101 node tests pass,
11 selected scale/deep tests skipped;76 DOM tests pass;12 candidate smoke checks
succeed. C-01:155 tests pass/no skips. No failures. Source reports retain commands.

Oracle directly imports pinned pure TS functions with esbuild0.28.2; no source
extraction or edits. `npm test --prefix tools/oracle`: **12 pass,0 fail,0 skipped**.
Initial37 direct-upstream goldens generated and --check verified. O-V01 independently
re-ran12 tests,37 goldens and8 probes; approved tested limited baseline. Lead added
3 regression observations (root-comma parse/format, reversed shared-anchor patch),
bringing corpus to40; generation and byte comparison pass.113 analyst candidates
are not counted as executable goldens yet. Corpus is not exhaustive P0 coverage.

Prototype mutation is tested only in disposable child processes. Value wire records
custom local prototype nodes and undefined/native-function tags; patch metadata tracks
new enumerable prototype names, not all possible prototype mutations. An empty marker
list does not prove absence of mutation. No Rust differential/parity tests exist yet.

E-001 reproductions/source review justify semantic escalation before implementation.
No Rust workspace, native/WASM core build, fuzz/property/benchmark evidence exists.
GitHub Actions evidence will be recorded separately after checkpoint push; do not infer
remote success from these local commands.

## First remote CI evidence / correction

Commit32cdd39: [Pinned reference oracle](https://github.com/jsonbro-labs/core/actions/runs/47671456168)
passed on GitHub Actions (Node24/Ubuntu); this includes12 harness tests and40 golden
checks. [Usage monitor tests](https://github.com/jsonbro-labs/core/actions/runs/47671456167)
failed29/30 because the mocked subprocess-cleanup test did not mock executable
lookup, exposing an unintended local Codex installation dependency. Lead added the
missing shutil.which mock; all30 synthetic tests now pass locally with PATH empty,
without Codex/account access. Monitor production code unchanged. Remote recheck pending.

Correction to immediately preceding iteration: the first local edit command had a
Python quoting error and did not change the test; its PATH-empty run also failed.
Commit8997674 therefore contained only the premature documentation, not the mock fix.
The next iteration applied the one-line mock successfully and actually passed30/30
with PATH empty. This records the error explicitly instead of rewriting history.

## Verified checkpoint CI

Code checkpoint **7577dc3c678302d3e946d2aefb132d081898ef38**:
- [Usage monitor tests](https://github.com/jsonbro-labs/core/actions/runs/47671577728):
  success, synthetic30-test suite on Ubuntu/Python3.12; no Codex/live account needed.
- [Pinned reference oracle](https://github.com/jsonbro-labs/core/actions/runs/47671577775):
  success,12 harness tests and40 byte-for-byte upstream golden checks on Ubuntu/Node24.

These are actual remote successes. Subsequent checkpoint documentation edits do not
change tested source. Full core CI/native cross-platform/WASM/runtime verification
remains unimplemented. Final live account reading remains normal; raw reading/reset
metadata cached outside repository, not included in this file. Upstream remains clean.

## Resume: E-001 approval, expanded corpus and foundation

User explicitly approved E-001 on2026-12-06. Original goldens unchanged;
tests/deviations/e001.json records separate approved Rust expectations.
A-02:18 oracle tests pass;113 candidate mappings verified;145 total source-derived
goldens verified (105 new:102 successful,1 expected error,2 partial;8 excluded
frontend observations). Lead inspected actual mapper/model/raw-apply diff.
R-01:37 of41 bounded native probe groups pass,4 regex mismatches; all2067 binary64
spellings match Node. Actual zero-import WASM smoke reproduces the4 regex failures.
This is dependency research, not core WASM runtime evidence. See report for limits.
ryu-js1.0.4 selected; regress is not a workspace dependency.

Lead foundation local checks: fmt, clippy workspace/all-targets warnings denied,
2 unit tests, wasm32-unknown-unknown build and workspace rustdoc all pass. No parser
or downstream parity yet. Native cross-platform/MSRV/WASM CI configured; remote
results remain pending for this new foundation. No benchmark/fuzz claim.

## M0 actual remote CI — e2a5210ca7690bfee91db059c6d04403e6421602

- [Rust core](https://github.com/jsonbro-labs/core/actions/runs/47672934761) success:
  Linux/macOS/Windows stable fmt/clippy warnings denied/tests/rustdoc; pinned1.93.1
  workspace tests and wasm32 build. Core unit tests2 passing, no parser tests yet.
- [Oracle](https://github.com/jsonbro-labs/core/actions/runs/47672934939) success:
 18 harness tests,113 mappings,145 direct-source goldens.
- [Usage monitor](https://github.com/jsonbro-labs/core/actions/runs/47672934965) success:
 30 synthetic tests, no live account required by CI.

This verifies foundation portability, not parser/diff functionality or full core
WASM runtime compatibility. M0 sign-off by Lead; M1 tokenizer implementation next.

## M1-T1 implemented, independent review pending

Actual local results after integration:
- `cargo test --workspace`:17 passed,0 failed/ignored (15 scanner+2 text foundation).
- fmt check, clippy workspace/all-targets warnings denied, core WASM build and
  workspace rustdoc pass. Initial export ordering needed rustfmt, then all passed.
- `cargo build -p jsonbro-cli` and `node tools/verify/tokenizer.mjs`:232 cases pass
  (unique fixture inputs plus160 deterministic malformed UTF16 samples), exact token
  fields/scalar tags/diagnostic kinds/messages/order/spans. Expected data comes only
  from pinned original Tokenizer. A separate65536-unit BMP JSON spelling comparison
  passes against JSON.stringify, including surrogate boundaries.
- Scanner limit/unit tests include input/token/repair bounds and generated progress/
  ranges/line starts. No controlled fuzz campaign, benchmark or full parser evidence.

Tokenizer implementer report TOKENIZER_IMPLEMENTATION.md is not independent
verification. Lead reviewed implementation and CLI adapter, but a separate verifier
has not yet reviewed this feature. Full M1 remains unverified. New scanner parity
CI is configured; results at this checkpoint are pending until an actual run returns.

Account entered checkpoint mode; no new feature/agent dispatched. Exact numerical
snapshot and UTC/local reset timestamps remain in external cache. Resume independent
scanner verification with a fresh quota reading; do not restart E-001 approval.

## M1 and M2 — 2026-12-24, local macOS aarch64 only

- `cargo test --workspace`: 33 passed. Includes all 61 goldens for tokenize, parse and
  format (two of them compare values under E-001) and 12 contract tests.
- fmt, clippy with warnings denied, rustdoc with warnings denied, wasm32 build: pass.
- Oracle: 18 harness tests, 113 candidate mappings, 145 goldens: pass.
- `tools/verify/differential.mjs`: 60,018 comparisons on each of 3 seeds on the final code.
  Before the review fixes, 96,002 on each of 5 seeds. No differences.
- The check can fail: four faults seeded in separate copies (duplicate detection, duplicate
  precedence, array-index boundary, repair order) were each caught.

Correction: an earlier version of the check skipped values whenever the input mentioned
`__proto__`. It now compares them with an own-property expectation from the reference.

### Independent review

The verifier did not write the code. Beyond the checks above it ran its own probes:
structure (263,663 comparisons on each of 3 seeds), escaped documents (400,000), 3 million
doubles, bytes against TextDecoder (60,000), records (40,000), 1.2 million documents fuzzed
for limits, spans and reparsing, and 60,007 inputs on wasm32 in Node. Six findings, all
fixed. After the fixes its number, structure, escape, byte and record probes, and 300,000
fuzz documents, were rerun by the Lead with no failures.

Not checked: this code on Linux or Windows, remote CI, wasm hosts other than Node, and real
allocator failure on native targets.

## M3 tree navigation — 2026-12-24, local macOS aarch64 only

- `cargo test --workspace`: 41 passed. The golden test now covers 73 fixtures, 12 of them
  for tree, document-model and fold-model. In `B-invalid-and-closer-characterisation` the
  answers for closing or missing lines are replaced by the expected refusal (E-002).
- fmt, clippy and rustdoc with warnings denied, wasm32 build, 18 oracle harness tests, 113
  candidate mappings and 145 goldens: pass.
- `tools/verify/differential.mjs` at its default size: 127,018 comparisons on each of 3
  seeds, no differences. It now includes tree, document-model, fold-model and copies.
- Seven faults seeded in separate copies were each caught; the unmodified copy passed.
- Generated 21 MB file, 1.5 million lines, native: format 60 ms, first fold state 5 ms,
  collapse 10 ms, expand 2 ms, 60 rows read in about 0.01 ms.

Correction: the check crashed at its default size when the tree operations were added,
because all results were read as one string. The Lead had run only smaller sizes. It now
runs in batches.

### Independent review

The same verifier as for M1 and M2, who wrote none of the code, used a separate adapter:
164,000 random documents with 4.43 million fold steps, 40 documents of up to 29,883 lines,
299,578 strings read as array positions, names around the 65,535-unit cutoff, indents up to
100,000, 135 million public calls with arbitrary arguments, and 63,008 documents on wasm32.
No mismatch beyond the listed exceptions and no panic. Its findings concerned the crash
above, E-002, three incomplete doc comments and memory; all are handled. The fixes changed
docs, the check and spare capacity, and were not reviewed again.

Not checked: Linux, Windows, remote CI, text near `u32::MAX` units, and the E-002 route in
a running extension.

## M3 graph model — 2026-12-24, local macOS aarch64 only

- `cargo test --workspace`: 48 passed. The golden test covers 76 fixtures, 3 of them graphs.
- fmt, clippy and rustdoc with warnings denied, wasm32 build, 18 oracle harness tests, 113
  candidate mappings and 145 goldens: pass.
- `tools/verify/differential.mjs`, now with graph and graph-model: 153,018 comparisons on
  each of 2 seeds on the final code, no differences.
- Six graph faults seeded in separate copies were each caught; the unmodified copy passed.
- Generated 21 MB file, native: 2,000-node graph 0.25 ms, `depth_that_fits` about 2 ms.

Independent review, with a separate adapter: 450,800 graphs from 50,080 documents, 76,360 of
them truncated, and 63,008 documents compared between native and wasm32. No mismatch and no
panic. The reference's x, y, width and height were rebuilt exactly from the output for every
graph. The review led to corrected doc comments and one added test, which were not reviewed
again.

Not checked: Linux, Windows, remote CI, and a real frontend.

## M4 comparison and patching — 2026-12-24, local macOS aarch64 only

- `cargo test --workspace`: 61 passed. The golden test covers 115 fixtures, 39 of them for
  comparison and patching. Five more, in which the reference uses inherited properties, are
  checked against the E-001 rule in `tests/diff.rs`. Seven alignment goldens are read in
  `align.rs`. Two goldens with a negative or fractional anchor cannot be expressed in the
  Rust types and are not compared.
- fmt, clippy and rustdoc with warnings denied, wasm32 build, 18 oracle harness tests, 113
  candidate mappings and 145 goldens: pass.
- `tools/verify/differential.mjs`, now with comparison, selections, patched text and
  hand-made changes: 213,018 comparisons on each of 2 seeds on the final code, no differences.
- Nine of ten faults seeded in separate copies were caught by the differential check. The
  tenth changed nothing: ordering arrays by depth was unnecessary, and is removed.
- Generated files, native against the reference in Node: 21 MB with 18,111 changes, compare
  about 230 against 385 ms and apply 65 against 85 ms; 300 arrays of 900 numbers with 76,754
  changes, compare 400 against 1,115 ms and apply 13 against 8 ms.

Correction: until the end of this milestone `golden.rs` skipped those five and said
`tests/diff.rs` checked them, but only two were there. All five are now, and pass.

### Independent review

The same verifier, who wrote none of the code, used a separate adapter. First round: 399,364
document pairs and 911,286 selections applied as the extension's view does, and 12,005 pairs
compared between native and wasm32. No mismatch except one caused by a `JSON.parse` bug in
Node 24.2.0, and no selection was refused. It found one defect: every change copied the names on its path,
so one long name could exhaust memory and trap on wasm32. Names are now shared. Five of its
12 seeded faults passed the regular tests; tests for them were added.

Second round, on that fix and the reuse of the last path in `apply`: 2.8 million hand-made
lists against the previous version, 253,854 pairs and 570,924 selections against the
reference, wasm32 again, and names up to 60 million characters. No mismatch and no trap. It
led to corrected doc comments, linear creation of long missing paths, an exact reservation
in `compare` and a test for a stale path, which catches that fault. These last changes were
not reviewed again.

Not checked: Linux, Windows, remote CI, the extension's running interface, and allocation
failure itself.

## M3 search — 2026-12-24, local macOS aarch64 only

- `cargo test --workspace`: 78 passed. The golden test covers 131 fixtures, 16 of them for
  search.
- fmt, clippy and rustdoc with warnings denied, wasm32 build, 18 oracle harness tests, 113
  candidate mappings and 145 goldens: pass.
- `tools/verify/differential.mjs`, now with generated searches: 313,018 comparisons on each
  of 6 seeds on the final code, no differences. About 16,000 searches a run have matches.
  Per run, 6 to 14 searches reached the first work limit. All were settled against Node, or
  slow in both, except one that Node rejected without trying.
- The engine alone against Node: 530,000 random patterns, 50,000 of them after the
  review's fixes, differ only in groups with flags, repeated group names and a few patterns that are slow in both.
  12,544 patterns for ignoring case: none differ.
- 47 faults seeded in separate copies by the verifier. Tests now catch all but four, which
  change nothing that can be observed.
- 9.6 MB document, 12 patterns: 12 to 390 ms. Compiling takes about 0.3 ms.
- WebAssembly, a minimal module with parse and format: search adds 108 KB, 44 KB compressed.

Correction: the differential check first skipped every search that reached the work limit,
on the claim that Node would be slow too. That was untrue and hid the defect below.

### Independent review

The same verifier, who wrote none of the code, used its own probes: 600,000 random valid
patterns, 168,421 short ones, 400,000 for error reasons and 570,000 whole searches against
the reference, 36,093 cases between native and wasm32, and a matcher written from ECMA-262
for groups with flags. No wrong match beyond E-003. It found one serious defect: a reference
to a group was charged its full length even where it did not fit or differed at once, so
`(.{3,})\1` failed on an ordinary 2 MB file. It also found classes that took 3.4 s and 1 GB
to compile, now 0.2 s and 12 MB, one wrong error reason and test gaps. All are fixed.

Second round, on those fixes: 788,421 patterns against Node or the standard and 2.4 million
range lists against the previous version, no mismatch. It found that the corrected check
failed on correct code for some seeds, that one test missed the fault it named, and wrong
statements about the limits. These are fixed, and were not reviewed again.

Not checked: Linux, Windows, remote CI, a real frontend, allocation failure, and on wasm32
the fixed engine beyond the build and six searches.
