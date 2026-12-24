# Analyst C — structural diff and selective patch

Task C-01, F-DIFF-001 / F-PATCH-001. Reference: read-only upstream
`../JSONBro`, develop SHA `4fa38f00ea70917bcb5e467ace4509f5bf44befb`.
Analysis only; no Rust or public API has been implemented. Source line references
below are relative to that upstream checkout. Proposed priorities require Lead sign-off.

## Separation and proposed scope

| Source | Classification | Migration boundary |
|---|---|---|
| `src/webview/array-align.ts:10–309` | Core | Stable keys, identity/LCS/index alignment and anchors. P0. |
| `src/webview/diff.ts:6–292` | Core | Diff data and iterative comparison; P0. |
| `src/webview/diff.ts:294–477` | UI | HTML, escaping, glyphs, DOM attributes and display summaries; exclude. Preserve structured paths/kinds/anchors separately. |
| `src/webview/diff.ts:479–683` | Core | Single/batch patch and container resolution; P0, with security escalation below. |
| `src/webview/diff.ts:685–758` | Core | Legacy single-operation revert; proposed P1. UI does not use it to undo batches. |
| `src/webview/views/diff-view.ts` | Mixed | Input validation/parse orchestration, limits and selection state can become pure orchestration; DOM, highlights, settings subscription, copy/save/history and notices stay frontend. |
| `src/settings.ts:12–48`, `package.json:350–395` | Mixed/infrastructure | Defaults and semantic configuration belong in core configuration; VS Code loading/schema stays frontend. |
| `src/webview/worker/document-worker.ts:36–119` | Infrastructure + formatting orchestration | No diff or patch operation. Global reads map, worker messages, UTF-8 streaming decoder, transfers and async lifecycle stay adapter-side. Reuses parser/pretty sink, not this pillar. No worker diff protection exists. |

P0 includes object/array/scalar comparison, strict suppression, deterministic edit
order, identity matching, bounded LCS fallback, typed paths/anchors, original-based
selection and batch apply. Proposed P1: standalone legacy revert and exposing
canonical keys/alignment scripts as public APIs (the algorithms themselves are P0).
Do not require IDs, HTML, selection UI, histories or filesystem APIs in portable core.

## F-DIFF-001 contract

Inputs: old/new parsed JS values; optional initial `path: string[]`; positional
`strictMode = false`; fifth parameter `CompareOptions` containing `alignBudget`.
Output: flat ordered `DiffResult[]`: type `added|removed|modified|unchanged`, string
path, parallel `key|index` kinds, present old/new values, and optional arrayAnchor.
`children` and `unchanged` are declared but never emitted by comparison
(`diff.ts:6–42,138–171,181–209`). Values are references, not cloned snapshots.
An initial path prefix is always marked `key`, even when numeric (`148–151`).

Comparison rules (`diff.ts:181–243`):

1. Both undefined: no change; old undefined: added; new undefined: removed.
   Undefined is absence; null is an ordinary scalar. JSON text normally cannot
   supply undefined, but direct exported functions and inherited properties can.
2. Two scalars use JS `===`; no string/number coercion. Null↔scalar and scalar↔
   container are modified. Object↔array replaces the entire value at its path.
3. Objects traverse a Set of old `Object.keys`, then unseen new `Object.keys`.
   Strict mode traverses only old keys. Each key is checked with `in`, which sees
   inherited properties: this is observably different from own-key maps.
4. Children run depth-first in that key order. The explicit work stack reverses
   pushed frames to preserve document order (`153–168`). Arrays follow alignment
   script order, recursively expanding each pair before its next script step.
5. Strict means suppress right-only object keys and array addition steps; it
   still reports removals, modifications and whole-value replacements. It does
   not mean strict JSON parsing, type checking, key order comparison, or positional
   arrays. Identity and LCS selection still inspect both complete arrays.
6. `CompareOptions.strictMode` is declared but ignored. Only the positional fourth
   argument controls strict mode (`38–42,142–145,163`). Preserve until explicitly
   approved as a deviation; expose one unambiguous Rust setting.

JS fidelity: numbers are binary64, so 9007199254740992 and 9007199254740993 parsed
as JSON compare equal; `-0 === 0`, and `1.0 === 1`. Parsed numbers retain no spelling
for this comparison. The actual lenient tokenizer replaces 1e400 with null plus a
`number-format` warning (`engine/tokenizer.ts:366–409`); direct `JSON.parse('1e400')`
returns Infinity, so oracle operations must distinguish text parsing from value
comparison. Direct NaN never equals itself. Nonfinite numeric direct inputs are
outside ordinary parser output, but matter to oracle protocol design.

Object order is ignored for equality but affects output order. JS own keys that
are canonical array-index strings enumerate numerically before other string keys;
other keys retain insertion order. Example old text
`{"b":0,"2":0,"1":0,"a":0}` versus new
`{"z":1,"a":1,"1":1,"2":1,"b":1}` produces paths `1,2,b,a,z`.
Numeric strings remain object `key` segments. Keys like `01`, `-0`, `4294967295`
are not canonical array indices and need explicit oracle fixtures. Key equality
and stable-key sorting follow JS UTF-16 strings; Rust Unicode scalar ordering is
not a safe replacement for sorting supplementary characters and BMP characters.

Dependencies: parser/number/key representation and UTF-16 fidelity from Analyst A;
path model from Analyst B. Size limits are not checked inside compareJson.

## Array alignment: exact precedence and limits

`array-align.ts:10–18,58–109,133–189`:

1. Try identity before budget and before prefix/suffix trimming. Both arrays must
   be nonempty and every element a non-null non-array object (the helper name
   “plain” does not check prototypes). Candidate keys, in order:
   `id`, `_id`, `uuid`, `key`, `name`.
2. First candidate whose values are unique within each side wins. Values must be
   defined, non-null, and not `typeof object`; strings/numbers/booleans are valid.
   Access is inherited-capable `item[key]`. Values compare by stableKey, so numeric
   1 and string "1" are distinct. Repeating id may fall through to unique uuid;
   lack of every candidate falls back to content alignment. No cross-side overlap
   is required for choosing an identity field.
3. Identity script traverses old order: pair each identity to its arbitrary new
   position, or remove. Then append unmatched new items in new order, all anchored
   at old length. Reordering matched records is intentionally ignored
   (`130–131`); modifications use old positions. Applying all changes need not
   reproduce target order, including a target insertion at its head.
4. Otherwise canonicalize every element, strip equal prefix first, then equal
   suffix without crossing prefix, and only then compare core length product
   against budget. Identity work, key creation, recursion, prefix/suffix and result
   size are not covered by this budget. Each nested array gets the full budget.
5. Default 1,000,000; fallback only when product **greater than**, so equality runs
   LCS. No normalization: zero/negative values are accepted; NaN prevents the >
   branch, Infinity permits unrestricted LCS. Frontend settings supply numbers
   with no minimum (`settings.ts:41–48`, package schema `387–395`). Nullish options
   use default. Avoid accepting pathological numbers silently in a Rust API;
   changing accepted settings requires an explicit compatibility decision.
6. Fallback pairs shared indices, removes old surplus ascending, then adds new
   surplus ascending anchored old core length; prefix offset shifts every index
   and anchor (`112–120,192–207`). Matching suffix still follows shifted core.

Canonical key (`array-align.ts:39–48`) is a complete recursive string, **not a
hash digest**: JSON.stringify primitive; arrays recursively join keys with comma;
objects sort own keys with JS `.sort()` and encode key:value pairs. No collision
checking or secondary equality check in alignment. On finite ordinary JSON values
it is a canonical structural serialization, with -0/0 collapsing. Infinity, NaN
and null all encode `null`; undefined/function encode `undefined`; sparse arrays
have additional direct-JS quirks outside JSON text. A canonical pair still recurses
through compareJson, so a collision need not hide a change, but can change the
chosen script. Object property order is canonicalized, array order is retained.
The recursive key builder can overflow on a deeply nested element although the
comparison traversal itself is iterative. Cyclic JS inputs are unsupported.

LCS (`216–263`): flattened Uint32 table with `(n+1)*(m+1)` cells, reverse fill,
matching key → diagonal; otherwise max(down,right). Reconstruction chooses
**remove on ties** (`245`, >=). Remaining removes precede remaining adds.
`zipChangeBlocks` (`269–308`) gathers each maximal run of any non-pair steps,
including interleaved add/remove runs, then pairs earliest removal with earliest
addition in order, emits surplus removals, then surplus additions. Those additions
anchor after the last removal consumed by the block, or at first original add's
anchor if no removal. Thus replacement is modified, not separate remove/add.
Duplicates use these same tie/prefix/suffix rules, not unique occurrence IDs.
Example `[a,b]→[b,a]`: remove0, pair1→0, add new1@old2;
`[a,a,b]→[a,b,a]`: pair0→0, remove1, pair2→1, add new2@old3.
For `[a,b]→[b,a]`, budget3 gives pairs0→0,1→1; budget4 runs LCS above.

Output paths (`diff.ts:246–289`): pair/removed paths are old indices; an added
leaf path is its new index, while arrayAnchor is the old insertion coordinate.
Nested prefixes still use old parent coordinates. `kinds` distinguishes digit
object keys from array indices. Frontend highlighting uses anchor to locate left
side for additions (`diff-view.ts:675–687`); it otherwise reuses old-coordinate
paths on right, so reordered identities may highlight the wrong record. UI-only.

## F-PATCH-001 contract

Inputs: original parsed document and ordered DiffResult subset; applyDiff wraps
applyDiffs with one element (`diff.ts:485–487`). No JSON Patch/RFC6902 protocol,
old-value precondition, IDs, state validation, authorization or typed error result
exists. Arbitrary handmade paths are accepted; generated nonoverlapping operations
are the intended domain. No resource/size limit is enforced in patch methods.

Batch algorithm (`502–543`):

1. First root-path operation wins over the entire batch, regardless of type/state
   or other operations. Removed root returns undefined; other types return that
   operation's newValue reference. No clone is made in this branch.
2. Otherwise clone original once using JSON.parse(JSON.stringify(original)).
   This drops non-JSON values, prototypes, alias identity, -0, and spelling, and
   can fail on excessive nesting, cycles, undefined root or BigInt. The result
   normally leaves original values unchanged, but inserted values are references
   and prototype traversal breaks the isolation guarantee (below).
3. Process input order: classify added/removed as array-structural if last kind
   is not explicit key and resolved parent is actually an array; modifications
   are value edits. Apply value edits immediately using original coordinates,
   queue structural edits. Classification sees earlier value edits.
4. Group structural operations by JSON-stringified parent path. Process groups
   deepest first; ties retain first group insertion order. Resolve containers in
   the modified clone, skip group if parent is no longer an array.
5. Rebuild each array at once. Removed indices: Number(last segment), integer
   only, collected into a Set. Added anchors: min(explicit anchor or integer
   segment/default array length, array length). There is **no lower bound or
   integer validation of explicit anchors**: negative/fractional/NaN insertion
   anchors are never visited and silently lose additions. Oversized anchors clamp
   to end. Insertions at an anchor retain input order, before retained old element;
   duplicate removals collapse; duplicate additions do not (`580–622`).

Resolution uses property lookup, not own properties (`546–555`). Missing/null
intermediate levels become [] for the **next** kind index, {} for next kind key;
without kinds, /^\d+$/ on next string guesses (`664–682`). Existing scalar
intermediate containers cause skip; missing root container may throw TypeError.
Setting added/modified directly assigns newValue; remove deletes object property
or uses splice for arrays misclassified as key (`624–655`). No oldValue check.
Overlapping handcrafted operations can depend on order. Even valid same-anchor
addition batches depend on supplied order, despite the order independence comment.

Selection boundary (`diff-view.ts:797–913`): displayed IDs are `diff-${index}`
(`diff.ts:344–364`), local to one comparison, not content-addressed. A fresh
comparison clears states (`diff-view.ts:454`). Pending state is implicit until
setState records applied/rejected. Rebuild filters original ordered diffs by
state==applied and reruns applyDiffs against original; rejected and pending rows
both leave content untouched. Undo changes state back to pending and rebuilds.
Consequently click order is independent even where direct applyDiffs input order
is not: UI always restores original diff order. Reject-all changes every row's
state, including previously applied rows, then rebuilds original. Apply-all uses
all diffs, including rejected rows, writes left, and compares again, replacing IDs
and state map. A null originalLeft prevents apply-all/rebuild entirely (`808,847`),
so valid null→value comparison cannot be applied through UI. This null guard is
not an engine semantic and should remain a frontend discrepancy.

Legacy revert (`700–757`) clones first, returns root oldValue if present, creates
parents as patch does, deletes additions (array parseInt+splice), inserts removed
array values (parseInt+splice), restores modified old values. Batch undo must use
original plus retained subset: sequential revert is explicitly unsound after
array shifts (`685–694`). Proposed P1 standalone compatibility API.

## Text orchestration and size boundary

`diff-view.ts:400–461`: read textareas, JS trim both, reject if either becomes
empty, then compare **maximum of the two trimmed UTF-16 lengths** against
maxDocumentSize. This is per-side, not sum; comparison is allowed at equality.
Whitespace outside the trimmed text does not count. A supplementary character
counts two code units; UTF-8 bytes and Unicode scalar count are wrong measures.
Defaults: strict false, align budget1,000,000, size25*1024*1024 =26,214,400;
settings are assigned directly with no clamp (`49–51,100–107` and
`settings.ts:12–22,41–48`). Negative size rejects every nonempty pair; zero also
rejects; NaN comparison never rejects. JS Infinity is unlimited. Empty-input check
precedes size check. No content parse is attempted on oversize rejection.

Then lenient JSONParser.parseWithStatus runs on both and diagnostics are combined
for UI repair count; parsed values are compared synchronously on UI thread,
regardless of worker formatting availability. Successful compare saves original
left, right and diffs and pretty-prints both with configured indent
(`443–487`). Patch UI writes with fixed indent2 (`879–883`); this frontend
inconsistency is outside structural core. File saving, history and notice strings
are adapter concerns. Size limits should be an explicit pure text-diff orchestration
option, not inferred filesystem behavior. Exported compareJson currently bypasses
it, so do not claim all diff entry points enforce limits.

## Findings and proposed discrepancy handling

These are upstream findings, not Rust parity failures. Lead owns final A–E
classification. No deviation approved here; preserve observable ordinary behavior
by default and escalate security/unsupported-value conflicts before architecture.

| ID | Proposed classification | Evidence / minimal reproduction | Proposed handling |
|---|---|---|---|
| C-DIFF-001 | B if spec assumes arrays ordered | `[{id:1},{id:2}]` vs reversed yields []; apply stays old order. Explicit upstream comment `array-align.ts:130–131`. | Preserve identity reorder semantics P0; do not assert universal apply-all==target. |
| C-PATCH-001 | B if spec promises input-order independence | `[0,3]→[0,1,2,3]` emits adds path1@anchor1,value1 then path2@anchor1,value2. Forward apply=[0,1,2,3], reversed=[0,2,1,3]. `diff.ts:601–603`. | Preserve ordered subset input; UI filter sorts implicitly by original order. Any new canonical sorting is a deviation. |
| C-PATCH-002 | B / D if fix requested | `[{id:1},{id:2}]→[{id:3},{id:1},{id:2}]` emits add path0 anchor2; apply=[{id:1},{id:2},{id:3}]. `array-align.ts:162–165`. | Preserve append anchor; target equivalence is identity-based. |
| C-SEC-001 | D/E escalation | Direct compare({}, JSON.parse('{"__proto__":{"analysisCMarker":42}}')) emits added path[__proto__,analysisCMarker], kinds[key,key], value42. Apply result serializes {}; Object.prototype.analysisCMarker becomes42. `diff.ts:218–238,553,670–676,641`. | Cannot reproduce global mutation in pure core; propose safe own-property semantics after human approval. Oracle process-isolate security cases. |
| C-SEC-002 | D/E escalation | compare(JSON.parse('{"toString":1}'),{}) yields modified path[toString], old1, new native function; JSON serialization omits newValue. Apply serializes {}. `in` sees inherited toString. | Oracle JSON transport alone loses observable type; define explicit unsupported-value tagging or approved own-key deviation. |
| C-SEC-003 | D/E escalation; shared with parser analysis | Actual JSONParser.parseFlexible('{"__proto__":{"analysisCMarker":42}}') has no own keys and local prototype marker42, no diagnostics; text diff {} against it is []. `engine/parse-sink.ts:33,92–94`. | Distinguish parse pipeline from direct JSON value oracle. Plain JSON.parse ingress does not match this parser behavior. |
| C-DIFF-002 | B / D if fixing API | fifth options.strictMode=true is ignored when fourth positional strict=false. | Preserve source behavior in oracle; one Rust config with documented mapping. |
| C-UI-001 | Out / D only for frontend migration | null original prevents apply/rebuild even for modified root. `diff-view.ts:808,847`. | Core root replacement works; do not adopt UI null sentinel into core. |
| C-LIMIT-001 | E only if claiming stronger protection | Alignment budget covers trimmed LCS product only, not key recursion or total document work. `array-align.ts:39–48,59–95`; clone recursion in diff.ts:510. | Typed resource limits/depth protection require documented accepted differences from unbounded upstream failure. |

Prototype experiment ran in a disposable Node process and deleted the marker in
finally. No upstream source or prototype remains modified. A structural JSON
engine need not implement native function values or prototype chains accidentally;
that is an architecture/escalation decision, not an already accepted correction.

## Tests, fixtures and oracle strategy

Executed (installed upstream dependencies; no tracked upstream edits):

```sh
npm test -- --runInBand --runTestsByPath \
  src/webview/__tests__/diff.test.ts \
  src/webview/__tests__/array-align.test.ts \
  src/webview/__tests__/dom/diff-view.test.ts
```

Actual: **3 suites passed; 155 tests passed, 0 failed, 0 skipped; 0 snapshots**.
Jest reported1.828s; this is test execution evidence, not a reproducible engine
benchmark. Relevant existing coverage: diff strict `diff.test.ts:139–337`, patch
`339–635`, null `638–678`, alignment/path kinds `680–715`, arrays/numeric keys
`717–801`, 28 parameterized roundtrip/subset assertions `804–850`, object depth
50,000/wide50,000/patch5,000 `853–902`; stable keys and LCS `array-align.test.ts:17–91`,
identities `93–145`, budgets `147–185`, identity scale20,000 `187–199`; DOM selection,
resolution/reject/apply and array stability `dom/diff-view.test.ts:208–513`, strict
`562–573`. Existing suites lack prototype, same-anchor reverse-input, exact size
boundary, LCS tie/duplicate ambiguity and identity head-insert roundtrip assertions.

Additional ephemeral Node direct-import observations reproduced the exact minimal
examples above, budget3/4 boundary, duplicate tie script, JS key order/rounding,
negative/fractional/oversize anchors, root alias and null-root TypeError. These
were observations, not a counted assertion suite; do not add them to155 test count.
Source-driven size/Unicode boundary fixture candidates were not executed as DOM
tests in this task. No Rust/WASM/native CI, property, fuzz or benchmark claim.

`tests/fixtures/analysis-c.json` contains small input/config/selection candidates,
not goldens. Operation names are descriptive proposals, not a public oracle API.
Lead should map them to the shared external oracle rather than change APIs around
this file. Compare results must preserve sequence, kinds, presence/absence of
values, and anchors. Never sort operations for equality. Selection should identify
original result indices and filter in comparison order; a separate raw patch
operation exercises caller-supplied order. Isolate unsafe prototypes before any
other request to avoid process-global contamination. Do not silently normalize
prototype-bearing parser results through JSON.stringify before comparison.

Next validation: oracle snapshots from the pinned source only; deterministic
property cases for nonidentity ordinary JSON (apply-all reaches target), identities
(compare-after-apply empty while order may differ), canonical-order subsets,
duplicate arrays, nested arrays with shifting parents and equal budget boundaries.
Use generated depth/wide/performance corpora later rather than huge tracked
fixtures. Observe stableKey depth failure separately from iterative object depth.
No recursive delegation or implementation undertaken.
