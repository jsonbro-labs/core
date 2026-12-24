# A-02 — Analyst corpus integration

Pinned upstream: `4fa38f00ea70917bcb5e467ace4509f5bf44befb` (read-only original source).
Branch: `migration/core-v0`. Reference results come from direct bundled TypeScript
execution, one isolated Node child per fixture; no expectation is derived from Rust.
E-001's approved own-property deviation applies to Rust only. The oracle preserves
ValueSink local prototypes, inherited function values and Object.prototype mutation.

## Classification and evidence

All113 analyst candidates have a deterministic fixture record. There are105 new
executable candidate fixtures:102 complete success projections,1 expected throwing
search, and2 explicitly partial model projections. Eight frontend cases have reasoned
exclusions and no golden. Together with the original40 unchanged fixtures, generation
and checking execute145 source-derived goldens. These are oracle fidelity evidence,
not Rust parity, independent verification, exhaustive P0 coverage or native CI evidence.

| Analyst | Complete success | Expected error | Partial | Excluded | Total |
|---|---:|---:|---:|---:|---:|
| A | 50 | 1 | 0 | 0 | 51 |
| B | 10 | 0 | 2 | 0 | 12 |
| C | 42 | 0 | 0 | 8 | 50 |

The mapper preserves source input/config distinctions: search term/options are
unwrapped from analyst A's nested config; C's strict flag becomes the positional
argument even when false and options.strictMode is true; path prefixes and caller
selection order are retained; text input uses recovering parser while supplied values
use strict JSON transport. Raw apply candidates call actual applyDiffs directly.
Original40 harness requests retain their legacy strictMode shorthand and golden bytes.

Typed expected errors include the source constructor name and UTF-16 message; the
invalid-regex fixture requires InvalidPatternError. A missing exception fails generation.
No stack/host paths are saved. Per-query invalid model observations retain the upstream
result or an explicit typed error. No expected throwing input is silently dropped.

The two partial B cases execute real core queries but omit frontend-embedded
formatPath and private valueOfSubtree/copyValue actions. No copied/reimplemented
frontend helper supplies an expectation. The six size/empty cases require DOM
DiffView orchestration, whose maxDocumentSize is not enforced by compareJson; two
selection-state cases also require frontend state. These remain gaps for a later
boundary adapter or independent source extraction decision, rather than fake parity.

## Per-candidate ledger

Fixture paths are `tests/fixtures/candidates/<analyst>/<mapped id>.json`; executable
matches are in `tests/golden/candidates/`. Candidate source IDs below are unchanged.

| Analyst | Source candidate ID | Mapped ID | Classification / operation | Rationale or gap |
|---|---|---|---|---|
| A | `a-bom-string` | `a-bom-string` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-crlf-position` | `a-crlf-position` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-empty` | `a-empty` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-escaped-json` | `a-escaped-json` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-escaped-newline` | `a-escaped-newline` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-extra-commas` | `a-extra-commas` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-extra-object-commas` | `a-extra-object-commas` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-incomplete-escape` | `a-incomplete-escape` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-indent-four` | `a-indent-four` | executable / format | Direct pinned source format execution; no Rust-derived expectation. |
| A | `a-indent-zero` | `a-indent-zero` | executable / format | Direct pinned source format execution; no Rust-derived expectation. |
| A | `a-jsonl-objects` | `a-jsonl-objects` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-jsonl-scalars` | `a-jsonl-scalars` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-keyword-keys` | `a-keyword-keys` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-mismatched` | `a-mismatched` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-missing-colon-comma` | `a-missing-colon-comma` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-missing-object-value` | `a-missing-object-value` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-ndjson-crlf` | `a-ndjson-crlf` | executable / format | Direct pinned source format execution; no Rust-derived expectation. |
| A | `a-negative-zero` | `a-negative-zero` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-nonfinite` | `a-nonfinite` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-number-semantics` | `a-number-semantics` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-order-duplicates-format` | `a-order-duplicates-format` | executable / format | Direct pinned source format execution; no Rust-derived expectation. |
| A | `a-order-duplicates` | `a-order-duplicates` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-prototype-key-format` | `a-prototype-key-format` | executable / format | Direct pinned source format execution; no Rust-derived expectation. |
| A | `a-prototype-key` | `a-prototype-key` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-raw-cr-string` | `a-raw-cr-string` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-recovery-mixed` | `a-recovery-mixed` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-root-comma-pretty` | `a-root-comma-pretty` | executable / format | Direct pinned source format execution; no Rust-derived expectation. |
| A | `a-root-comma` | `a-root-comma` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-search-case` | `a-search-case` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-code-unit` | `a-search-code-unit` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-cross-token` | `a-search-cross-token` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-decoded` | `a-search-decoded` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-default` | `a-search-default` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-empty` | `a-search-empty` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-encoded` | `a-search-encoded` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-invalid` | `a-search-invalid` | expected-error / search | Direct source InvalidPatternError, typed stable projection; exact message recorded in golden. |
| A | `a-search-js-regex` | `a-search-js-regex` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-keys` | `a-search-keys` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-lowercase-expansion` | `a-search-lowercase-expansion` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-values` | `a-search-values` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-search-zero-width` | `a-search-zero-width` | executable / search | Direct pinned source search execution; no Rust-derived expectation. |
| A | `a-tokenizer-forms` | `a-tokenizer-forms` | executable / tokenize | Direct pinned source tokenize execution; no Rust-derived expectation. |
| A | `a-trailing-comma` | `a-trailing-comma` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-trivia-only` | `a-trivia-only` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-unicode-format` | `a-unicode-format` | executable / format | Direct pinned source format execution; no Rust-derived expectation. |
| A | `a-unicode-units` | `a-unicode-units` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-unknown-escape` | `a-unknown-escape` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-unmatched` | `a-unmatched` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-unterminated-lf` | `a-unterminated-lf` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-utf16-spans` | `a-utf16-spans` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| A | `a-valid-string-root` | `a-valid-string-root` | executable / parse | Direct pinned source parse execution; no Rust-derived expectation. |
| B | `B-copy-property-and-value` | `B-copy-property-and-value` | partial / document-model | copyValue strips property prefix using private visual-view helper; core node preview, path and property-preserving subtree are observed, clipboard/value-stripping action is not executed. |
| B | `B-fold-text-policy` | `B-fold-text-policy` | executable / fold-model | Direct pinned source fold-model execution; no Rust-derived expectation. |
| B | `B-fold-toggle-depth-expose` | `B-fold-toggle-depth-expose` | executable / fold-model | Direct pinned source fold-model execution; no Rust-derived expectation. |
| B | `B-graph-folded-depth-flags` | `B-graph-folded-depth-flags` | executable / graph-model | Direct pinned source graph-model execution; no Rust-derived expectation. |
| B | `B-graph-sibling-reservation` | `B-graph-sibling-reservation` | executable / graph-model | Direct pinned source graph-model execution; no Rust-derived expectation. |
| B | `B-invalid-and-closer-characterisation` | `B-invalid-and-closer-characterisation` | executable / document-model | Direct pinned source document-model execution; no Rust-derived expectation. |
| B | `B-path-array-number-coercion` | `B-path-array-number-coercion` | executable / document-model | Direct pinned source document-model execution; no Rust-derived expectation. |
| B | `B-path-syntax-and-escaping` | `B-path-syntax-and-escaping` | partial / document-model | formatPath is embedded in visual-view frontend module; display strings are not projected. Segment resolution and subtree queries execute directly. |
| B | `B-root-scalar` | `B-root-scalar` | executable / document-model | Direct pinned source document-model execution; no Rust-derived expectation. |
| B | `B-tree-order-duplicates` | `B-tree-order-duplicates` | executable / document-model | Direct pinned source document-model execution; no Rust-derived expectation. |
| B | `B-tree-types-nested-empty` | `B-tree-types-nested-empty` | executable / document-model | Direct pinned source document-model execution; no Rust-derived expectation. |
| B | `B-tree-unicode-repaired` | `B-tree-unicode-repaired` | executable / document-model | Direct pinned source document-model execution; no Rust-derived expectation. |
| C | `anchor--1` | `c-anchor--1` | executable / apply | Direct pinned source apply execution; no Rust-derived expectation. |
| C | `anchor-0.5` | `c-anchor-0.5` | executable / apply | Direct pinned source apply execution; no Rust-derived expectation. |
| C | `anchor-999` | `c-anchor-999` | executable / apply | Direct pinned source apply execution; no Rust-derived expectation. |
| C | `budget--1` | `c-budget--1` | executable / align | Direct pinned source align execution; no Rust-derived expectation. |
| C | `budget-0` | `c-budget-0` | executable / align | Direct pinned source align execution; no Rust-derived expectation. |
| C | `budget-3` | `c-budget-3` | executable / align | Direct pinned source align execution; no Rust-derived expectation. |
| C | `budget-4` | `c-budget-4` | executable / align | Direct pinned source align execution; no Rust-derived expectation. |
| C | `container-type` | `c-container-type` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `duplicates-tie` | `c-duplicates-tie` | executable / align | Direct pinned source align execution; no Rust-derived expectation. |
| C | `empty-before-limit` | `c-empty-before-limit` | excluded-frontend / — | Trim/empty/per-side UTF-16 size validation lives in DOM DiffView.compare, not exported JSONDiff.compareJson; no pure-source entry point enforces maxDocumentSize. Do not silently model this as plain diff. |
| C | `first-root-wins` | `c-first-root-wins` | executable / apply | Direct pinned source apply execution; no Rust-derived expectation. |
| C | `head-add` | `c-head-add` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `identity-fallback-uuid` | `c-identity-fallback-uuid` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `identity-head-add` | `c-identity-head-add` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `identity-modified-reorder` | `c-identity-modified-reorder` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `identity-name` | `c-identity-name` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `identity-reorder` | `c-identity-reorder` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `identity-string-number` | `c-identity-string-number` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `ignored-options-strict` | `c-ignored-options-strict` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `inherited-tostring` | `c-inherited-tostring` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `initial-prefix` | `c-initial-prefix` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `negative-zero` | `c-negative-zero` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `nested-shifted-arrays` | `c-nested-shifted-arrays` | executable / patch | Direct pinned source patch execution; no Rust-derived expectation. |
| C | `noncanonical-numeric-keys` | `c-noncanonical-numeric-keys` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `null-original-ui` | `c-null-original-ui` | excluded-frontend / — | Selection state transitions and null-original guard live in DOM DiffView, outside exported pure JSONDiff; ordered raw patch selections are covered separately. |
| C | `null-scalar` | `c-null-scalar` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `number-spelling` | `c-number-spelling` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `numeric-guessed-array` | `c-numeric-guessed-array` | executable / apply | Direct pinned source apply execution; no Rust-derived expectation. |
| C | `numeric-key-enumeration` | `c-numeric-key-enumeration` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `numeric-object-path` | `c-numeric-object-path` | executable / apply | Direct pinned source apply execution; no Rust-derived expectation. |
| C | `object-order` | `c-object-order` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `overflow-tokenizer` | `c-overflow-tokenizer` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `prefix-suffix-budget` | `c-prefix-suffix-budget` | executable / align | Direct pinned source align execution; no Rust-derived expectation. |
| C | `prototype-direct-value` | `c-prototype-direct-value` | executable / patch | Direct pinned source patch execution; no Rust-derived expectation. |
| C | `prototype-text-parser` | `c-prototype-text-parser` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `rounded-integer` | `c-rounded-integer` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `scalar-type` | `c-scalar-type` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `selection-canonical-click-order` | `c-selection-canonical-click-order` | excluded-frontend / — | Selection state transitions and null-original guard live in DOM DiffView, outside exported pure JSONDiff; ordered raw patch selections are covered separately. |
| C | `shared-anchor-forward` | `c-shared-anchor-forward` | executable / patch | Direct pinned source patch execution; no Rust-derived expectation. |
| C | `shared-anchor-reverse` | `c-shared-anchor-reverse` | executable / patch | Direct pinned source patch execution; no Rust-derived expectation. |
| C | `size-above` | `c-size-above` | excluded-frontend / — | Trim/empty/per-side UTF-16 size validation lives in DOM DiffView.compare, not exported JSONDiff.compareJson; no pure-source entry point enforces maxDocumentSize. Do not silently model this as plain diff. |
| C | `size-equal` | `c-size-equal` | excluded-frontend / — | Trim/empty/per-side UTF-16 size validation lives in DOM DiffView.compare, not exported JSONDiff.compareJson; no pure-source entry point enforces maxDocumentSize. Do not silently model this as plain diff. |
| C | `size-per-side` | `c-size-per-side` | excluded-frontend / — | Trim/empty/per-side UTF-16 size validation lives in DOM DiffView.compare, not exported JSONDiff.compareJson; no pure-source entry point enforces maxDocumentSize. Do not silently model this as plain diff. |
| C | `size-trim` | `c-size-trim` | excluded-frontend / — | Trim/empty/per-side UTF-16 size validation lives in DOM DiffView.compare, not exported JSONDiff.compareJson; no pure-source entry point enforces maxDocumentSize. Do not silently model this as plain diff. |
| C | `size-utf16` | `c-size-utf16` | excluded-frontend / — | Trim/empty/per-side UTF-16 size validation lives in DOM DiffView.compare, not exported JSONDiff.compareJson; no pure-source entry point enforces maxDocumentSize. Do not silently model this as plain diff. |
| C | `strict-array-add` | `c-strict-array-add` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `strict-array-remove` | `c-strict-array-remove` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `strict-nested` | `c-strict-nested` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `strict-object` | `c-strict-object` | executable / diff | Direct pinned source diff execution; no Rust-derived expectation. |
| C | `zip-surplus` | `c-zip-surplus` | executable / align | Direct pinned source align execution; no Rust-derived expectation. |

## Task report

1. **Task/role:** A-02, oracle corpus integrator.
2. **Completed:** classified all113 analyst candidates, executed105 in isolated direct-source
   oracle children, and added105 new source goldens without changing the existing40.
3. **Files:** tools/oracle/{oracle,generate,test,candidates}.mjs, tools/oracle/README.md,
   tests/fixtures/candidates/**, tests/golden/candidates/**, this report.
4. **Decisions:** explicit positional strictMode/path inputs; raw apply operation; richer
   direct document/fold/graph projections; typed opt-in expected errors; explicit frontend
   exclusions/partial gaps. No Rust architecture/API decision made here.
5. **Actual verification:** npm test --prefix tools/oracle passed18 tests;
   candidates.mjs --check verified113 deterministic mappings; generate.mjs --check
   verified145 direct-upstream goldens, including1 expected error and8 exclusions.
6. **Counts:**18 passing tests,0 failing,0 skipped. Golden check145 passing,
   0 differing;105 executable candidate cases and8 explicitly excluded candidate cases.
7. **Discrepancies:** source inherited/prototype behavior remains observable despite
   approved Rust E-001. Invalid-line fabricated node observations preserved. Options-only
   strictMode is ignored by source when the actual positional argument is false.
8. **Limitations:**2 partial frontend helper projections;8 frontend-only cases;
   no new large-scale/property/fuzz/performance, WASM or native CI evidence in this task.
9. **Open questions:** lead to decide whether frontend helper/orchestration extraction
   belongs in a separate oracle adapter; this task leaves the source untouched.
10. **Next action:** lead reviews the mapping/projection changes and chooses the remaining
    adapter boundaries before claiming complete feature coverage; run Rust differential
    checks only after the new operations have an intentional Rust counterpart.
