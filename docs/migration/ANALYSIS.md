# JSONBro Core behavioural specification

Reference: `LucianCrainic/JSONBro`, develop **4fa38f00ea70917bcb5e467ace4509f5bf44befb**.
Status: **Phase1 source/scope gate APPROVED by Lead on2026-12-06**, after human
approval of E-001, corpus review and dependency probes. Feature implementation/
verification gates remain mandatory; no full engine parity claim.
The Lead reviewed all three analyst reports and directly inspected parser entry points,
sinks, tokenizer/diagnostics, line/path/node model, graph contract, diff object traversal,
array identity matching, patch resolution and array rebuilding. Full rule/message/source
line detail lives in the linked reports; those details are part of this specification.

## Evidence and module map

- [Parse/repair/format/search/input](ANALYSIS_PARSE.md) — A-01: 186 focused upstream
  tests and 20 asserted edge probes passed, no failures/skips. 51 candidate cases.
- [Tree/graph/navigation](ANALYSIS_MODEL.md) — B-01: 101 node tests passed, 11 selected
  scale/deep tests skipped; 76 DOM tests passed; 12 candidate fixture smoke checks.
- [Diff/alignment/patch](ANALYSIS_DIFF.md) — C-01: 155 upstream tests passed, no
  failures/skips. 50 candidate cases. No implementation by analysts.
- Full original baseline: 714 passed, 8 skipped, 27 suites passed/1 skipped. Counts
  above overlap the baseline and each other; never sum them as unique coverage.

Pure engine sources are `src/webview/engine/{tokenizer,recovering-parser,diagnostics,
parse-sink,pretty-sink,text-store,line-index,node-view,path-index,document-search}.ts`
and `src/webview/{array-align,diff}.ts` processing methods. Mixed boundaries:
`formatter.lineSpans` is pure, HTML painting is UI; graph topology/fold/budget logic
is pure, x/y/constants/edgePath are pixels; diff-view trim/size orchestration is
portable, DOM/history/notices/selection events are UI. Worker transport, filesystem,
VS Code settings access, rendering, timers, clipboard and keyboard bindings are out.
History eviction policy could be pure P1; persistence/clocks/crypto remain adapters.

## Feature contracts

The provisional P0 scope below follows the mandate. Existing behaviour and new
mandated capabilities are explicitly distinguished. No P0 feature is dropped.

| Feature / priority | Inputs -> outputs and exact reference rules | Config / dependencies | Edge/tests / verification |
|---|---|---|---|
| F-PARSE-001 P0 | UTF-16 CharSource -> tokens/events/value, diagnostics and line starts. Iterative value/key/separator states; first root, recovery machine as A report. ValueSink overwrites duplicate keys and JS integer keys reorder; PrettySink retains event order. | Core input/depth/node/output limits to be designed; JS binary64, UTF-16 strings. Sources tokenizer.ts, recovering-parser.ts, parse-sink.ts. | Empty/scalars/BOM/comments/bad separators/root-comma/predecode; tokenizer/json-parser/document-model tests. Direct oracle typed values and token offsets. |
| F-REPAIR-001 P0 | Exact repair kind/severity/message/offset/length/line/column; stable offset sort, same-offset emission order; escaped-quotes prepended. Structural flag follows kind membership, not severity. | Parser/LineMap. diagnostics.ts and scanner/parser report sites detailed in A. | EOF spans may extend beyond end; CR alone is not newline; trailing-comma kind never emitted. Golden messages as UTF-16 arrays; compare full order and fields. |
| F-FORMAT-001 P0 | Parser events -> formatted text/line metadata; LF, no final LF, colon-space, inline empty containers, all duplicate/source-order keys. JSON.stringify string spelling and JS String(number). | indent default2; core validates explicit finite integer config. pretty-sink.ts; formatter lineSpans pure token classification. | -0 prints0, lone surrogates escaped, binary64 rounding. Root-comma anomaly can yield invalid concatenated output. Byte-for-byte oracle formatting; idempotence/validity properties need documented supported preconditions. Compact minifier is mandated new capability with separate tests, no original API/oracle target. |
| F-SEARCH-001 P0 | Formatted lines + term -> ordered line/start/end UTF-16 matches and truncated. Plain JS lowercase/indexOf; regex JS g/gi without u/m/s; skip zero width; scopes require whole-match containment in one token. | matchCase=false, regex=false, scope=all; cap50,000, exact cap marks truncated. document-search.ts + formatter.lineSpans. | Escapes searched as printed; case expansion may displace columns; no multiline. Upstream find-widget coverage, oracle; portable JS-regex backend remains lead investigation before API. |
| F-TREE-001 P0 | Ordered formatted nodes, root line0, closer lines excluded; decoded keys, ordinal, kinds, full previews/subtree copies, segment paths and folds/visible windows. First duplicate path wins; arrays use JS Number aliases. | Caller-owned fold state, hide-closers policy; source line-index/node-view/path-index modules. No viewport/selection pixels. | IDs valid for one document; typed invalid/stale/closer rejection mandated. Node-view/path-index/document-model and UI boundary tests. Oracle text/nodes/path/fold mapping; checked native queries. |
| F-GRAPH-001 P0 | Document + fold state -> node IDs/depth/collapse/expand metadata, edges and truncation. Reserve direct siblings before descendants; nodes sorted by line, edges in traversal order. | budget default2000. graph-layout.ts:68–211 topology projection only. | budget0 -> empty/nontruncated; output budget does not bound original temporary child allocation. Oracle omits all geometry. Graph tests; bounded Rust output/property checks. |
| F-DIFF-001 P0 | Old/new semantic values -> ordered flat operations, paths/kinds, old/new values, anchors. Object key order ignored for equality, controls output order. Strict suppresses right-only additions. Identity before LCS before index fallback. | strict=false, alignBudget1,000,000; LCS uses trimmed product > budget; per-array budget. diff.ts:138–292, array-align.ts. | Identity candidates id,_id,uuid,key,name; reordered records ignored; tie removes first; exact budget boundary runs LCS. Diff/align tests + oracle sequence, never sort results for parity. E-001 blocks object semantics. |
| F-PATCH-001 P0 | Original document + ordered selection -> updated value. Root op first wins; otherwise one JSON clone, value edits, deepest array structural groups, same-anchor additions in supplied order. | Original diff indices for selection; no frontend state/IDs. diff.ts:485–683. New typed patch validation/errors required. | Full apply need not reproduce identity target order; reversing shared-anchor additions changes result. Preserve quirks. Diff/DOM tests and isolated oracle. E-001 blocks inherited traversal/native function behaviour. |
| F-INPUT-001 P0 | String/bytes with explicit decoding -> parse/format. Reference accepts json/jsonl/ndjson/txt filenames but uses same single-root parser. UI trim, file TextDecoder replacement/BOM stripping are separate adapters. | No filesystem in core. worker.ts/client and format/diff-view boundaries as reports. | Multi-root JSONL reports trailing content and keeps first value. New explicitly selected record API is mandated functionality, with its own tests/spec, not falsely claimed reference parity. General parse default preserves reference single-root behaviour. |

P0 source evidence: token/repair positions are upstream source coordinates; formatted
node/key/copy coordinates refer to formatted text. Original source-to-node spans do
not exist in upstream ParseSink. The mandated Rust source mapping is a new extension:
model absent/synthetic/predecoded spans explicitly, retain token lexemes/coordinates,
and verify new invariants separately instead of fabricating oracle parity.

## Fidelity resolutions and outstanding decisions

- **Numbers:** binary64 rounded values, signed -0 until formatting, no semantic
  distinction1 vs1.0; retain source lexemes separately. 1e400 -> null/warning,
  NaN/Infinity words -> null/info. JS exponent spelling must be reproduced.
- **Keys/order:** ordered event projection includes duplicate and integer-like keys;
  value projection is later-wins with JS own-key enumeration. No unique path for a
  duplicate; first match is observable. E-001 concerns prototypes only.
- **Unicode:** JS strings may contain isolated UTF-16 units. Rust String alone is
  insufficient. Preserve code units internally/at boundary; byte and UTF-16 spans
  must be named separately. No silent lossy surrogate replacement.
- **Input:** raw string BOM becomes a bare word; adapter trimming/UTF-8 BOM decoding
  differ. LF records lines, CRLF one newline, CR alone none. Invalid bytes cannot
  enter &str; bytes API needs explicit strict/replacement policy and typed failure.
- **Predecoded inputs:** escaped-JSON probe <=16Mi UTF-16 units, only if original
  strict parse fails and decoded strict parse succeeds. Reports after predecode
  address decoded coordinates; do not claim raw mapping without conversion.
- **Depth/size:** upstream parser/comparison traversal iterative, stableKey and JSON
  clone recursive; indentation can grow quadratically. Typed input/output/depth/node/
  work limits are mandated. No arbitrary-size safety or performance claim.
- **Array/patch:** record identity reorder is not a change; unmatched identities append
  on apply. Same-anchor additions retain selection order. Roundtrip properties must
  distinguish content/identity semantics from exact target order; do not weaken a
  genuine violated precondition silently.
- **Regex:** ECMAScript code-unit/case/lookaround/backreference behaviour is P0.
  A Rust regex subset is not automatically equivalent. Backend/resource strategy is
  an architectural investigation, not a reason to silently drop support.
- **Known defects:** preserve root-comma invalid formatting, exact cap truncation,
  long-key metadata loss and array path aliases pending separate approvals. Typed
  rejection of invalid IDs/resource overflows is already mandated by robustness.
- **Prototype semantics:** E-001 is human-approved; all prototype-sensitive names are own data.
  Original evidence preserved, approved expectations separate. See [ESCALATION.md](ESCALATION.md) for executable evidence/proposal.

## Configuration mapping

| Original setting | Disposition |
|---|---|
| indentSize | Core formatting option; extension clamps1..8, raw sink unvalidated. |
| search.defaultScope | Core per-search default/config, frontend persists preference. |
| strictDiff | Core comparison option; map positional upstream argument, not ignored fifth-argument field. |
| maxInlineSize | Frontend editable/worker dispatch threshold; out of core. |
| diff.maxDocumentSize | Frontend. The reference checks it in its view, per side, on trimmed text, equality allowed, default26,214,400; no core function takes text to compare. `Limits::max_input_units` bounds each side when it is parsed, without trimming. |
| diff.arrayAlignBudget | Core per-array trimmed LCS product cap, default1,000,000. |
| history.maxEntries/maxEntrySize/maxTotalSize | Optional P1 pure policy; storage/history UI out, defer initial implementation pending P0. |

## Scope gate / oracle assessment

Lead-selected provisional P0: all table features, compact formatting, explicit JSONL
records, token/source evidence, source lookup, portable fold/window queries and graph
topology. P1 deferred: history retention/pinning policy, legacy revert adapter,
incremental/streaming parse and cross-edit stable IDs. Pixel graph layout is Out
under explicit charter constraints. No production frontend enters the core.

Oracle directly imports the pinned pure TS functions, not extracted reimplementations.
It checks commit/clean tracked source, uses one process per request, labels unsupported
operations, preserves code units/signed zero/type/prototype metadata, and projects
only graph geometry out. Initial40 direct-upstream goldens cover all pillars; 12
harness tests pass. Analyst candidate lists113 total await integration and broader
repair/configuration/resource coverage. Large fixtures must be deterministic external
generation. This is initial oracle trust evidence, **not Rust differential parity**.
Independent O-V01 reviewed the initial37-golden corpus,12 tests and8 probes;
approved as a limited baseline. Three later goldens add root-comma/shared-anchor
observations and passed regeneration checks; not separately called independent coverage. Gate cannot approve until E-001 is resolved, oracle
review blockers closed, full P0 fixture coverage/source questions reviewed, and proposed
architecture/API recorded. No M0 foundation or feature implementer dispatched.

## Lead gate sign-off — 2026-12-06

All pillar reports and direct source reviewed; full P0/P1 scope is the table above.
A-02 mapping code/projections reviewed: all113 candidates accounted for,105 new
source-derived goldens,8 frontend-only cases explicitly classified,2 partial frontend
helper projections. Total145 goldens;18 harness tests pass. No P0 core function
excluded: new size/copy/original-span/record/minifier contracts get separate tests.
R-01 reviewed: ryu-js1.0.4 matches2067 finite samples; regress0.12.0 has four concrete
no-u gi mismatches and is rejected as a drop-in backend. Matching specification is
resolved; backend correction/resource enforcement is mandatory before M3 sign-off,
not an approved matching deviation. Original probe evidence stays in research report.
Selected architecture D-005/API.md: flat occurrence arena + separate own-value
projection, UTF16 strings/spans, f64/ryu-js, typed bounds, no global state. No remaining
source ambiguity blocks M0/M1. Source scope review gate approved; implementation gates
will not accept an uncorrected search backend. No Rust feature parity asserted.
