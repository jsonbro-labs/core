# Independent behavioural oracle review

Task O-V01; role independent verifier; 2026-12-06. Report-only ownership.
Reference: JSONBro `develop`, pinned commit
`4fa38f00ea70917bcb5e467ace4509f5bf44befb`.

## Trust assessment

**Approved as a limited, direct-upstream baseline for the current 37 fixtures.**
The oracle is suitable for collecting pre-escalation evidence. This does not sign
the Phase 1 feature gate, establish comprehensive P0 coverage, approve a behavioural
deviation or verify any Rust implementation. No oracle implementation blocker was
found for its documented initial corpus. Human resolution of prototype/inherited-key
semantics remains necessary before a portable core contract is finalised.

## Work completed and source inspection

Read AGENTS, PLAN and oracle implementation/generator/tests/README/configuration,
selected fixtures and goldens. Inspected pinned upstream directly:

- `engine/recovering-parser.ts`: `parseJson` uses ValueSink, `parseInto` performs
  escaped-document preparation; the oracle calls these original entry points.
- `engine/parse-sink.ts`: `ValueSink.attach` assigns keys through ordinary object
  indexing, making `__proto__` affect the local prototype rather than an own entry.
- `diff.ts`: `expandObject` combines own key enumeration with inherited `in` checks;
  `applyDiffs`, `resolve`, `ensureParent` and `applyValueChange` explain the observed
  inherited-function diffs and Object.prototype writes.
- `engine/graph-layout.ts`: original graph nodes expose line/depth/x/y/collapse flags;
  edges are line endpoints. Oracle removes geometry while preserving topology/order.
- `engine/document-search.ts`: original plain/regex/scoped search and InvalidPatternError.
- `engine/node-view.ts`: node keys, preview and formatted subtree extraction.

Upstream HEAD matched the pin and tracked-file status was clean after review. No
upstream tracked file was edited. Root/upstream MIT notices agree. No reference
implementation was copied into or replaced by custom behavioural code.

## Provenance and execution

`loadReference` checks the exact SHA and clean tracked tree before bundling absolute
imports from the external checkout with esbuild 0.28.2, then imports the in-memory
bundle. The selected pure functions are executed directly, not reimplemented.
Every successful CLI result includes the pinned SHA; generated goldens add fixture
and feature IDs. Pin mismatch has an automated rejection test. The dirty-tree guard
was inspected, not experimentally tested by modifying the read-only source.

CLI invocations execute one request per process. Generator uses one fresh process
per fixture with a 15-second timeout and 32 MiB output cap. This confines the observed
upstream prototype mutation between cases. The exported `execute` function is not a
sandbox; README correctly warns against repeatedly executing hostile patch requests
in a shared process. Failure, timeout and unsupported-operation outcomes are not
silently emitted as successful golden expectations.

## Actual verification results

On the existing macOS/Node v24.2.0 environment:

| Check | Result |
|---|---|
| `npm test --prefix tools/oracle` | 12 passed, 0 failed, 0 skipped/cancelled |
| `node tools/oracle/generate.mjs --check` | 37 direct-upstream goldens verified byte for byte; no writes |
| Independent focused probes | 8 passed, 0 failed |
| Upstream tracked status after review | clean |
| Usage check before bounded work and at end | live normal state, exit 0 |

The lead added local-prototype wire support during this review; reviewer read the
current implementation and the updated `prototype-value-sink` golden/test. The
observed 12-test run includes that regression. Numeric usage readings and reset
snapshots remain outside tracked files.

Eight independent probes, run in an ephemeral Node heredoc without repository edits:

1. Undefined/function type tags and NaN spelling are preserved by valueWire.
2. A parsed lone high-surrogate key/lone low-surrogate value and null local prototype
   survive the typed projection.
3. Invalid regex exits 1 with a structured error.
4. Invalid selected diff index exits 1 with a structured error.
5. Malformed request JSON exits 1 with a structured error.
6. Unsupported minify operation returns explicit unsupported result and exits 2.
7. A patch modifying inherited `toString` records the upstream modified diff while
   adding no new Object.prototype key (limitation below).
8. The next fresh process handles a normal patch without contamination metadata.

The seventh probe intentionally records a projection limitation; its passing assertion
must not be interpreted as complete global-prototype-state observability.

## Wire fidelity and intentional projection

- Flat tagged values preserve JavaScript number spelling, including negative zero,
  NaN/Infinity when present, without JSON numeric coercion. Parser overflow itself
  is repaired to null by upstream, as the existing test confirms.
- Strings, decoded keys, diagnostic messages and path segments use UTF-16 code units;
  lone surrogates survive strict JSON transport. Token offsets remain original JS
  UTF-16 positions. Formatted text strings are safely escaped by JSON.stringify.
- Own object-entry order is retained through Object.keys, including JS integer-key
  enumeration. Duplicate-key collapse in ValueSink and duplicate-preserving pretty
  events are separately observable rather than forced into one model.
- Current wire includes nonstandard local object prototypes as additional node indices
  and null prototypes explicitly. This avoids hiding the parser's __proto__ behaviour.
- Undefined and functions have non-executable type tags. Function identity, function
  properties and executable content are deliberately not reproduced by those tags.
- Diff ordering, path segment kinds, array anchors and selected-index order are forwarded.
  Tree node/path/subtree values are original upstream results. Graph geometry is an
  explicitly documented projection; geometry parity is not claimed.

## Discrepancies, limitations and open questions

### O-L001 — Global prototype metadata is limited to added enumerable key names

For strict transport request
`{"op":"patch","oldValue":{},"newValue":{"__proto__":{"toString":42}}}`,
the diff reports the inherited function-to-number modification, but
`prototypeAdded_utf16` is empty: `toString` was already a non-enumerable prototype
property. Default Object.prototype is also intentionally omitted from valueWire.
Thus this metadata cannot certify absence of mutation or capture changed/deleted
prototype properties and values. Process isolation still confines the effect.

Action: retain this limitation in the escalation/contract. If full mutation-state
parity is later required, expand instrumentation deliberately; do not treat an empty
added-key list as proof of purity. Do not repair upstream behaviour inside the oracle.

### O-L002 — Initial corpus and request contract are incomplete by design

37 fixtures are not a complete feature suite. Minification is explicitly unsupported;
JSONL currently exercises multiple-root behaviour rather than an independently
specified line protocol. The patch operation compares then selects generated diffs;
it does not expose arbitrary forged patch operations. Large/resource-limit workloads,
full search/repair boundaries and exhaustive operation-selection permutations remain.
Analyst candidate lists without `request` are intentionally not counted as coverage.
The generator currently checks executable fixtures, not a feature-completeness matrix
or stale orphan goldens. Per-fixture caps are test-harness limits, not engine limits.

Action: after the human decision, finish the source specification/coverage matrix and
add targeted fixtures without altering expectations to accommodate Rust failures.

### O-L003 — Representation and runtime boundaries

valueWire has no cycle/alias table; finite JSON-derived values and local prototypes
in current fixtures are supported, arbitrary cyclic JS graphs are not certified.
Generator JSON.parse/JSON.stringify normalises provided value transport; use textual
oldInput/newInput for cases requiring precise original text/lexemes. Function tags
are not full JS function semantics. Node's ECMAScript/RegExp runtime is the oracle
host, not a proof of equivalence to every VS Code/browser version. No WASM runtime
or Rust API evidence exists in this review.

No new user-visible compatibility decision is made here. The concrete blocker to
engine implementation remains the lead's already identified human decision on safe
own-property semantics versus preserving inherited/prototype behaviour.

## Files, decisions and recommended next action

Only reviewer-created file: `docs/migration/ORACLE_REVIEW.md`. No implementation,
source, fixture or golden edits; no commits, pushes or delegation. Architectural and
scope decisions remain with Lead Architect. Proposed technical decision: retain this
oracle as faithful source evidence while documenting its projection boundaries.

Recommended next action: integrate this report with source analysis, escalate the
prototype/inherited-key deviation with concrete examples, and hold engine
implementation until the required human decision. After resolution, complete the
analysis gate and extend fixtures for the approved contract. No claim of exhaustive
behavioural parity or Rust verification is justified yet.
