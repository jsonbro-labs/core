# B-01 — Tree, graph, navigation and source model

Status: Phase 1 behavioural analysis, no Rust implementation. Analyst B owns this
report and `tests/fixtures/analysis-b.json` only. Reference: read-only upstream
`LucianCrainic/JSONBro`, develop SHA `4fa38f00ea70917bcb5e467ace4509f5bf44befb`.
All `src/...` references below are relative to that pinned upstream checkout.
Recommendations are proposals for the Lead's Phase 1 gate, not accepted deviations.

## Module boundaries and consumers

| Source | Classification | Migration boundary |
|---|---|---|
| `src/webview/engine/line-index.ts:39–246` | Core | Formatted line offsets, depths, node kinds, subtree ends, child counts, quoted-key ranges, sibling ordinals. Transfer buffers are JS infrastructure rather than the Rust API. |
| `src/webview/engine/line-index.ts:268–584` | Core with view-owned state | Node/closer filtering, fold state, visible row mapping and exposure are portable integer queries. A caller owns each fold state; document data is immutable. |
| `src/webview/engine/node-view.ts:15–146` | Core plus presentation strings | Structured types/keys/indexes/counts, formatted scalar spelling and copy slices belong in core. English summaries can be adapter presentation but preserve reference outputs in compatibility oracle. |
| `src/webview/engine/path-index.ts:29–158` | Core | Segment-path lookup, ancestry and array ordinals. No JSONPath expression parser exists. |
| `src/webview/engine/pretty-sink.ts:14–179` | Core | Formatted text/index emitted by parser events. Replace global `INDENTS` cache at lines 20–27 with per-operation data; do not carry global mutable state into Rust. |
| `src/webview/engine/text-store.ts:15–178` | Core storage strategy | Chunked string, UTF-16 reads/slices; chunk transport is adapter infrastructure. A single append can exceed 1 Mi code units; the threshold flushes pending text, it does not split large appends. |
| `src/webview/engine/document-search.ts:65–165` | Core, mixed dependency | Search uses formatted lines and UTF-16 columns; `formatter.lineSpans` supplies pure token classification despite its UI module location. Extract classification from markup generation. Analyst A owns full search fidelity. |
| `src/webview/engine/graph-layout.ts:68–211` | Mixed | Parent/child topology, fold pruning, budget selection, truncation and depth counts are core; x/y, box dimensions, midpoint placement, width/height and `edgePath` (218–226) are pixel layout and excluded by charter. |
| `src/webview/worker/document-worker.ts:29–119` | Mixed infrastructure | Caller supplies strings/bytes and decoding policy; worker protocol, globals, transfer lists and progress messages stay outside core. `parseInto(source, PrettySink)` is the core call. |
| `src/webview/views/visual-view.ts:111–180,221–257,671–879` | Mixed UI | Shared selection, keyboard events, clipboard, breadcrumb DOM and rebuild timers are frontend state. Path formatting and extracting a container value are pure helpers currently embedded here. |
| `src/webview/ui/document-pane.ts:96–277`, `ui/virtual-list.ts:11–210` | Frontend | Keep rendering, scroll, overscan, measurement, requestAnimationFrame, 30M-pixel spacer ceiling and proportional scroll mapping out. Extract integer visible-range queries only. |
| `src/webview/ui/graph-canvas.ts:14–22,118–181,255` | Frontend | Consumes topology/layout and `nodeAt`; SVG, pan, zoom, clipping, hit tests and label limits remain adapter work. |
| `src/views/tree-items.ts`, `src/views/history-view.ts` | Frontend | VS Code sidebar/history tree items are not JSON document nodes. |
| `src/history-store.ts:104–260` | Mixed, proposed P1 policy | VS Code Memento, clocks, crypto and recent-file URIs stay outside core; pure eviction/dedup/clip policies can be extracted later with caller-provided metadata. |

Architectural consumers: FormatView holds formatted text/search; VisualView shares
that exact document between text, tree and graph, sharing one tree/graph fold state
(`visual-view.ts:244–251`). Its adjacent "source" pane displays the **formatted**
document (`245–248,687–697`), not raw input. DiffView independently formats each
side (`diff-view.ts:255`); `revealPath` repeatedly drops the last path segment until
it finds a node (`697–710`). Do not embed that diff-selection fallback into exact
path lookup, which must continue to report missing paths.

## F-TREE-001 — formatted document identity and hierarchy (P0)

**Inputs/dependencies:** recovered parser events; indent defaults to 2
(`pretty-sink.ts:38–55`), UI settings constrain it to 1–8. **Outputs:** formatted
text and line table, plus node/type/path/subtree queries. `PrettyDocument` contains
only `text` and `lines` (`14–17`). No JavaScript object is needed for visualisation.

Exact rules:

1. Node identity is a zero-based **formatted line number**. Root is line 0.
   Nonempty containers use an opener node line, descendants, then a separate closer
   line of the opener's depth. Empty `{}`/`[]` stay on one line and are not foldable
   (`pretty-sink.ts:142–162`). Closer lines are text, not tree/graph nodes
   (`line-index.ts:268–281`). IDs need not be contiguous among tree nodes. They
   remain valid for one formatted document only; rebuilding/reformatting resets
   fold and selection state (`document-pane.ts:95–102`). There is no cross-edit ID
   stability contract.
2. The line table records starts, depth, kind (scalar=0/object=1/array=2/closer=3),
   inclusive closer line (`foldEnd`, 0 sentinel), direct child count, quoted-key
   range and zero-based ordinal. Root/scalars/closers default most metadata to 0.
   Direct children preserve parser event order. Stepping a child skips to its
   closer+1, so a descendant is not counted twice. Array ordinals restart for each
   parent (`pretty-sink.ts:114–139`; `path-index.ts:86–95`).
3. Parent is the nearest earlier line one depth shallower (`path-index.ts:130–138`).
   This is valid for node lines of a well-formed PrettyDocument; it is not an
   original-source ancestry query and is not specified for closer lines. Root has
   no parent. The upstream index does not store a parent pointer or first-child
   pointer; Rust may store these to improve query cost without changing results.
4. Node types are `object,array,string,number,boolean,null`. Containers come from
   kind; scalars are classified by formatted spelling: leading quote => string,
   exact true/false => boolean, exact null => null, else number
   (`node-view.ts:33–60,89–100`). `preview` is complete scalar text including string
   quotes/escapes, with property/indent/trailing comma removed (`67–77`). No scalar
   preview length cap exists. Child count is 0 for scalars. Containers return
   `no properties`/`empty`, `1 property`/`1 item`, or plural counts (`79–87`).
5. `key` decodes JSON spelling, empty for root/array elements; empty-string object
   key is also empty but has a nonzero key range. `indexed` is exactly keyRange
   length==0 && line>0; `index` is then stored ordinal, otherwise -1
   (`node-view.ts:33–59`). The UI labels an empty-string object key as `root` because
   it tests key truthiness (`visual-view.ts:573–577`); preserve structured metadata,
   leave that UI bug outside core.
6. Property keys are emitted in parser order, including duplicates and integer-like
   names (`pretty-sink.ts:83–91`). This differs from a ValueSink/JS object, which
   overwrites repeated keys (`parse-sink.ts:77–95`) and enumerates integer keys by
   JS object rules. Parser warns that later duplicate value wins
   (`recovering-parser.ts:387–401`) but that message is not true for tree text,
   which contains both occurrences. Do not construct the tree through a deduped
   map or `serde_json::Value` and lose this evidence.

**Configuration/edge cases:** repaired malformed input inherits parser recovery;
root scalar/empty container is still one node; input `''` is repaired to a root
value by the parser, not a truly empty LineTable. Depth saturates at 65,535
(`line-index.ts:91–98`), offsets/fold ends/counts/ordinals use unsigned 32-bit columns,
key length unsigned 16-bit. No resource limits in these modules stop overflow.
Keys whose **encoded** spelling exceeds 65,535 UTF-16 units are recorded with zero
length (`185–190`), producing incorrect key/index/type/path results. See B-D03.

**Tests:** `node-view.test.ts` (types, escaped keys, array index=499, preview,
copying, closer filtering); `path-index.test.ts` (metadata and serialization);
`document-model.test.ts:57–162` (format/index/20K-depth), `359–369` (growth).
**Oracle:** return formatted text, each line's raw columns, node views for nonclosers,
parent/children derived from the index. Compare ordering and exact scalar spellings;
do not compare only JS-parsed values. Separate root scalar and duplicate fixtures.

## F-TREE-001 — paths and navigation (P0)

**Inputs:** formatted document and `string[]` segments, or a node's line ID.
**Outputs:** exact node line or -1 (`NOT_FOUND`), or root-to-node string segments.
Source: `path-index.ts:29–158`; human-readable path helper
`views/visual-view.ts:864–874`.

- Empty segment vector resolves to root 0. For each object, compare
  `JSON.stringify(segment)` with the stored quoted property spelling, scanning
  direct children and skipping subtrees. Return **first** duplicate occurrence.
  Object keys that look numeric remain names (`43–77`). Missing key, empty
  container, or descent into scalar => -1.
- Arrays apply `Number(segment)` and require `Number.isInteger`. This accepts
  `''`, whitespace, `00`, `-0` as 0 and `01`, `+1`, `1e0`, `1.0`, `0x1` as 1.
  Negative indices, fractional/nonfinite values and too-large ordinal => -1.
  This is observable compatibility, not canonical JSON Pointer index parsing.
- `pathForLine` returns [] for line<=0 or >=lineCount (`103–108`). For a valid
  nonroot node, find each parent upward and push decoded key or array sibling
  count; reverse at end. Result for second duplicate property equals first's path,
  so general path/ID round-trip is false with duplicates. No unique path encoding
  exists for duplicate occurrences. Slash, tilde, dot, quotes and empty keys are
  ordinary segment contents; segments are not JSON Pointer escape sequences.
- `formatPath` yields `$`, numeric-only segments as `[digits]`, ASCII identifier
  segments as `.name`, otherwise `[JSON-string]`. It does not consult container
  types: object key `"0"` displays `$[0]`, key `"01"` displays `$[01]`. It is a
  display/copy formatter with no corresponding expression parser, not a lossless
  typed path. Public Rust segments should remain authoritative.
- Up/down use visible row order and clamp at endpoints; from no selection both
  select row0. Right opens a closed container, otherwise enters its first visible
  child; right on scalar does nothing. Left closes an open container, otherwise
  chooses nearest prior depth-1 parent (`visual-view.ts:700–750`). Keybindings and
  mutable selection stay frontend-owned; parent/first child/next visible queries
  suffice to reproduce these behaviours.

**Cost:** exact path lookup scans direct siblings at each level, not full
subtrees. It is not O(depth) when containers are wide. Reverse path finds parents
by scanning backwards, and counts array siblings afresh (`130–147`); worst cases
can revisit substantial preceding text for each level. Rust parent pointers and
recorded ordinal avoid that cost while preserving the answer.
**Tests:** `path-index.test.ts` covers scalar/empty/missing paths, numeric object
keys, escaped/prefix keys, nested arrays, wide 20K rows and node-line round-trip
for unique keys; `dom/visual-view.test.ts:242–279` covers keyboard behaviour and
`297–334` copying. Existing tests do not establish duplicate or numeric alias
rules; B-01 probes below do.
**Oracle:** query both directions and formatted display independently. Compare []
versus missing sentinel explicitly. Add duplicate paths without assuming bijection.

## F-TREE-001 — spans, Unicode and copying (P0 formatted coordinates)

**Inputs:** formatted document, line ID, original source only for diagnostics.
**Outputs:** line text, key range, scalar spelling, formatted subtree/value text.

- Every `TextStore.length`, `charCodeAt`, `slice`, line start/end, key offset/length
  and search column is in **UTF-16 code units**. `TextStore.charCodeAt` returns one
  JS unit; offsets are not bytes or Unicode scalar/grapheme counts
  (`text-store.ts:33–40,59–60,98–141`). E.g. a quoted `😀` key has length4, not3
  Unicode scalars or6 UTF-8 bytes. `TextStore.slice` clamps start to0 and end to
  total, returns empty for inverted/outside spans. It can split surrogate pairs.
- Line start includes indentation. End is exclusive of newline, equal next
  start-1 or document length (`line-index.ts:242–245`). Property range includes
  JSON quotes and escapes in **formatted output**, excluding colon-space. Scalar
  value range is not stored; node-view derives it from line/key spelling.
- `subtreeText` slices from node's line start to closer's line end (or same-line
  end), removes final separating comma, dedents by current line's indentation
  (`node-view.ts:116–146`). It **includes the property name**: copying `tags` gives
  `"tags": [\n  "a"\n]`; root/array elements have none. This is a materialised
  copy proportional to output size, despite the source comment describing one
  slice as constant-cost; dedent splits/maps/joins every copied line.
- Copy scalar value is `preview` and preserves JSON quotes/escaping. Copy container
  value first obtains subtree text then strips one initial quoted-name + colon +
  whitespace with `/^"(?:[^"\\]|\\.)*":\s/`
  (`visual-view.ts:777–797,876–879`). Copy subtree retains that name. Clipboard and
  success/error notification stay outside core.
- There is **no original node span map**. ParseSink events carry no ranges
  (`parse-sink.ts:10–18`), PrettyDocument has no raw text/spans, worker returns
  formatted chunks/index/diagnostics/sourceLength only (`document-worker.ts:83–94`).
  Diagnostic source offsets are also JS units despite the byte-offset comment
  (`diagnostics.ts:38–43`); original diagnostic line/column are 1-based via LineMap
  (`79–110`). Parser predecode/recovery can further change coordinates; Analyst A
  owns those cases. Do not label formatted spans as original-source correspondence.
- Worker UTF-8 TextDecoder uses streaming chunks to preserve characters across
  byte boundaries and default replacement for malformed byte sequences
  (`document-worker.ts:44–69`). Decoding is not in this tree model. A Rust API
  accepting `&str` cannot receive invalid UTF-8; byte-input decoding policy must
  be specified separately. Also coordinate with Analyst A on lone surrogate
  strings, which Rust UTF-8 strings cannot directly represent.

**Tests:** `document-model.test.ts:1–55` (TextStore cross-chunk/clamped reads),
`node-view.test.ts` (copy/dedent), `dom/visual-view.test.ts:281–334,458ff`
(copy and formatted source), node metadata serialization tests.
**Oracle:** compare code-unit coordinates and exact copied strings; include astral
key, BMP value, escaped newline and repaired text. For Rust expose explicitly
named byte/UTF-16 coordinates (or conversion functions), never silently reinterpret
upstream numbers. Original-node spans are a separate proposed extension; expose
absence rather than fabricate a one-to-one mapping for repaired/synthetic nodes.

## F-TREE-001 — folds and bounded visible windows (P0)

**Inputs:** immutable line table, caller-owned fold state, optional hide-closers
policy, toggle/depth/expose operations, integer row/range. **Outputs:** visible
count, row->line, line->row/-1, collapsed flags, hiding ancestor, bounded node rows.
Source: `line-index.ts:283–584`. Text panes show closer lines by default; tree
uses `alwaysHidden: isCloserLine`. Use an enum/policy in Rust, no frontend callback
required for the two demonstrated consumers.

- Initial state fully expanded. Baseline `collapseDepth` is null; toggled set
  holds exceptions. `isCollapsed(line)` is baseline depth>=threshold XOR toggled
  (`330–334`), even for noncontainers. `toggle` ignores nonfoldable lines.
- `collapseAll` sets threshold0. `collapseBelowDepth(d)` opens all containers at
  depth<d and closes those at depth>=d, clears toggles. `expandAll` clears threshold
  and toggles (`345–374`). Bulk operations override earlier exceptions.
- A collapsed opener remains visible, hides lines opener+1 through inclusive
  closer. Nested collapsed state remains remembered if outer toggled open.
  Reindex scans in ascending order, skips entire collapsed subtrees, merges
  overlapping/adjacent hidden intervals (including always-hidden closers), stores
  cumulative hidden counts (`389–446`). Full expansion can require O(lineCount)
  closer ranges; it is not constant-memory just because collapse-all is compact.
- `lineAt(row)`/`rowAt(line)` use binary searches over hidden intervals
  (`449–504`). `rowAt(hidden line)` => -1. Root row0 always remains with normal
  JSON documents. `foldHiding(line)` returns innermost collapsed ancestor;
  `expose(line)` flips every collapsed ancestor once, then reindexes once, returning
  whether any opened (`511–584`). Exposing a closer cannot remove hide-closers
  policy, so such a line can remain hidden.
- Upstream does not have a public materialised visible-window model: UI asks for
  [from,to), loops row->line, then renders those only
  (`document-pane.ts:234–277`). Rust should support the same caller-controlled
  finite range through an iterator or bounded vector; no viewport pixels, DOM,
  overscan or scroll ratios in core. Limit returned rows and preview bytes/units
  explicitly; whole scalar previews and subtree copies otherwise remain unbounded.

**Existing tests:** `document-model.test.ts:166–357` covers nested toggles,
collapse-all, depth equivalence, expose, row/line inverses, compact collapsed
ranges and scale. `node-view.test.ts` covers permanent closer filtering.
`dom/virtual-list.test.ts` covers frontend-only rendering window constraints.
**Verification:** differential state-operation sequences, then compare visible
lines and mappings for valid ranges; property checks visible rows are increasing,
no closer in tree policy, inverse mapping for visible lines, double-toggle returns
same rows, exposure changes only necessary ancestors. Test independent states
on one document and stale/foreign IDs separately through Rust typed-error tests.

## F-GRAPH-001 — topology, fold pruning and budget (P0)

**Inputs:** same PrettyDocument and caller fold state; node budget defaults2000
(`graph-layout.ts:30,57–78`). **Outputs for core:** ordered node IDs/depths,
collapsed/expandable metadata, parent->child edges, truncated flag. **Excluded
outputs:** x/y/width/height/box sizes, SVG path/curves and pixel arrangement.

- Root always claimed when table nonempty and budget>0; zero/negative budget or
  empty LineTable returns no nodes/edges and truncated=false. Empty raw input
  still normally parses to root null, so distinguish it from empty LineTable.
- Visit frames iteratively; never emit closer lines. A foldable container's
  direct children are opener+1 onward, stepping over each subtree. Closed
  containers have no graph children. Empty containers are nonexpandable.
- **Reservation order matters:** remaining=budget-1. Upon first visiting a parent,
  enumerate its available direct children, set truncated if count>remaining, claim
  the first remaining children, decrement remaining **before** descending. Emit
  this parent's edges immediately in child order; push children reversed to visit
  first child first (`97–123`). Siblings already queued consume budget ahead of
  early siblings' descendants. This is not a simple preorder node prefix.
- Finish nodes bottom-up, then sort nodes by line ascending (`126–150`). Edges
  remain in parent-visit order, each parent's edges preceding descendant edges.
  Every emitted edge connects emitted nodes and each nonroot has one parent.
  A node's `collapsed` field is raw FoldState.isCollapsed and can be true even
  for a scalar under a depth baseline; `expandable` is isFoldable (`137–145`).
- Example `{"a":{"x":1},"b":{"y":2},"c":3}`, budget4 emits line IDs
  `[0,1,4,7]` (root,a,b,c), edges0->1,0->4,0->7, truncated=true. Budget5 adds x
  (line2) before y, nodes `[0,1,2,4,7]`, edges retain root edges then1->2.
- `depthThatFits` scans **all** noncloser lines by depth, accumulates counts;
  returns max(0,overflowDepth-1), or depth-count array length if all fit
  (`170–188`). For root+depth1 children, all-fit result2; this is a collapse
  threshold, not max node depth. UI first switches to graph, checks truncation,
  then applies that threshold once per new document
  (`visual-view.ts:523–546`); automatic graph framing belongs to frontend policy.

**Budget limitation:** graph output is bounded but childrenOf materialises *all*
direct children before slicing (`107–112,196–210`). A wide input can allocate O(width)
extra despite budget1. Rust can lazily take up to remaining+1 to detect truncation,
while preserving sibling reservation and edge order. Do not advertise total work
or transient memory bounded solely by node budget without evidence. Validate budget
as a finite integer in Rust; JS NaN/fraction/infinity are not meaningful public
Rust configuration.

**Tests:** `graph-layout.test.ts` tests nodes/edges/folds/budget0/default/truncation,
20K-depth explicit-stack traversal, `depthThatFits`, plus UI-only pixel positions
and edgePath. `dom/visual-view.test.ts:342–451` asserts tree/graph fold/selection
consistency. Oracle may retain pixel data for diagnosing upstream, but Rust parity
must project it out and keep node/edge membership/order/metadata/truncation.
**Property checks:** <=budget emitted nodes, connected rooted tree, no closers,
ordered IDs, unique IDs, parent before descendant in document order, no hidden
subtrees, deterministic result. Do not require budget-prefix monotonicity beyond
the actual reservation algorithm. Deep and broad generated cases need explicit
stack and checked counts. Pixel tests remain evidence for why layout is excluded.

## Recommended scope and API constraints (Lead decision required)

| Area | Priority | Recommendation |
|---|---|---|
| Node hierarchy/types/order, duplicate preservation, segment paths, formatted spans and copy helpers | P0 | One recovered ordered model; preserve original lexemes/source evidence where parser exposes it. Distinguish unique NodeId from nonunique path and formatted LineId if architecture uses an arena. |
| Portable fold state, hide-closer policy, row/line mapping and finite visible-window iteration | P0 | Needed for large TUI/GUI/WASM consumers without duplicate business logic; frontend owns selection and per-view fold lifetime. |
| Bounded graph topology and depth counts | P0 | Extract independently of all pixel data; preserve reservation order and default budget for parity. |
| Original source->node mapping beyond diagnostics | P1 extension | Not present upstream; optional/synthetic spans require parser design. Do not block faithful formatted correspondence or pretend this has an oracle. |
| Pixel graph layout/curves, virtual scroll geometry, rendering, clipboard, keyboard binding, debounce | Out | Explicit frontend responsibilities under charter2.3. Retain pure parent/visible-neighbour queries to support interactions. |
| History dedup/caps/pinning policy | P1 | Portable logic is feasible; do not pull VS Code storage, clocks or native crypto into core. Caller supplies time/sequence, core returns decisions. Requires Lead scope review; not a P0 drop. |
| Incremental parsing, streaming parse and cross-edit stable IDs | P1 research/deferred | TextStore/worker chunk reading is not an incremental parser: parse starts at readEnd. Full rebuilt documents invalidate IDs. No existing incremental observable contract found. |

History evidence for P1: limits50 entries per kind,128KiB per document,5MiB combined
(`history-store.ts:40–52`); bytes use UTF-8, unlike model coordinates. Entry size
clips each diff side separately; hashes are of retained clipped content, dedup
preserves name/pin (`131–166,268–274,341–369`). Pure `applyBudget` caps **unpinned**
entries per kind, reserves pinned entries regardless of size, then newest seq/time
first across both lists; first newest unpinned kept even over total budget if no
pins were kept, stops at first subsequent overflow (`284–330`). Pin limit10,
recent files20 are UI/history policies (`23–32`). Clipping strips trailing U+FFFD,
including a genuine final replacement character at a cutoff. Avoid a casual
"history fits its budget" guarantee: exceptions are intentional. Existing
`src/__tests__/history-store.test.ts` covers policy; not rerun by B-01.

Suggested bounded API capabilities (not prescribed foundational names): typed
same-document NodeId/LineId validation; parent/root/ordered child iterator;
children page(offset,limit); path segments and exact resolve; subtree/formatted
value spans; copy materialisation with explicit caller budget; node preview(limit)
with truncation metadata; fold visible_count/row_at/line_at/visible_rows(range);
graph(max_nodes,fold_state) returning topology/truncated; optional separate
depth counts. Frontends derive their own pixel layouts and window sizes. Preserve
an unrestricted compatibility path for exact full copy/preview when requested.

Reject invalid/out-of-document IDs, closer-as-node IDs, overflow and impossible
configuration with typed errors instead of emulating bogus memory defaults.
Keep IDs tied to a document or verify generation on every lookup; no panics,
wrapping or unchecked recursion. This safety boundary is mandated by charter2.5;
Lead confirmed typed invalid-ID rejection is already authorised by that mandate;
its precise public error/ID contract remains foundational API work.
Potential O(depth²) formatted indentation output means explicit-stack parsing
alone does not provide a memory bound. Enforce configurable maximum input,
output, depth and node counts with checked arithmetic; coordinate defaults and
parity range with Analyst A before foundation.

## Discrepancies / fidelity questions found

IDs are local to this report; Lead assigns central register IDs/classifications.
No accepted deviations and no Rust mismatch claims exist yet.

| ID | Evidence / observed behaviour | Required handling |
|---|---|---|
| B-D01 | Duplicate warning says later wins; PrettySink retains both, lookup first; ValueSink overwrites later. | Preserve both processing paths; oracle must not dedup tree. Decide explicit duplicate occurrence API without changing segment-path answer. |
| B-D02 | `Diagnostic.offset` byte comment conflicts with UTF-16 implementation; Unicode probe True offset17/column18 after `😀` and `é`. | Document units; conversion explicit. Analyst A owns diagnostic/predecoded-coordinate details. |
| B-D03 | Encoded key length65,536 drops keyRange length to0; nodeAt becomes indexed and type string with key+value preview; path missing. | Characterise as reference defect, escalate before fixing user-visible supported input; proposed wider ranges/resource error need Lead decision. |
| B-D04 | Invalid line99 nodeAt returns whole formatted document as number preview; closer becomes indexed number; pathForLine invalid returns[]. | Typed validation boundary; no valid caller should receive these fabricated nodes. |
| B-D05 | Numeric alias array paths accepted; copied numeric object path resembles array index. | Preserve exact segment resolution and legacy path formatter by default; typed path display may be separate future API. |
| B-D06 | Graph node budget bounds output, not transient direct-child arrays; node copy/preview unbounded. | Bounded iterators/output budgets preserve supported results, document work bounds accurately. |
| B-D07 | Depth saturates u16, text/index fields may wrap u32, indentation can grow quadratically. | Checked resource limits and portability tests; no claim of arbitrary-size/depth support. |

## Verification executed by B-01

1. Read-only pin check: upstream HEAD equals declared SHA. No upstream tracked
   source/ref/config changes, commits or pushes by B-01.
2. Focused node command:
   `npx jest --runInBand --selectProjects node --runTestsByPath src/webview/__tests__/node-view.test.ts src/webview/__tests__/path-index.test.ts src/webview/__tests__/graph-layout.test.ts src/webview/__tests__/document-model.test.ts --testNamePattern='^(?!.*(scale|at scale|far past the call stack)).*$'`
   **4 suites pass;101 tests pass,0 fail,11 skipped;112 total.** Large/deep/scale
   cases deliberately excluded for bounded analysis; no benchmark result claimed.
3. Focused DOM boundary command:
   `npx jest --runInBand --selectProjects dom --runTestsByPath src/webview/__tests__/dom/visual-view.test.ts src/webview/__tests__/dom/virtual-list.test.ts`
   **2 suites pass;76 tests pass,0 fail,0 skipped.** These verify upstream UI
   separation evidence, not Rust or native/WASM compatibility.
4. Ephemeral Node require hook transpiled TypeScript in memory with installed
   TypeScript, without tracked writes. Printed actual outputs for ordered integer
   keys/duplicate, astral/BMP+repair diagnostics, empty/special/numeric keys,
   thirteen numeric alias/missing segments, seven graph budgets0–6, invalid and
   closer IDs, and a65,536-unit encoded key. Findings are recorded above; these
   were observational probes, not an assertion suite. No golden generated.
5. Usage helper live checks permitted normal operation. No account identifiers,
   percentages, timestamps or raw snapshots are written here or in fixtures.
6. Parsed fixture JSON with Python and smoke-executed all **12 cases**, with their
   applicable path/fold/graph operations against pinned upstream: **0 failures**.
   This validates fixture readability/query applicability, not expected outputs.
   Final upstream `git status --short` was empty and HEAD remained pinned.

Fixture file contains input/operation/config/query cases only, deliberately no
expected outputs. Lead's external oracle should evaluate them against pinned TS.
No claim of core completion, differential parity, fuzzing, performance, CI or WASM
verification is made by this report. Source review confirms deep explicit-stack
logic, but omitted scale tests must be included in later independent verification
with resource-aware settings. Open decisions: accepted compatibility envelope for
long-key/depth overflow; legacy display path versus typed formatter; original span
extension priority; pure history P1; explicit bounded-query defaults.
