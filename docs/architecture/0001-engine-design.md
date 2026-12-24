# D-005 — Engine architecture and initial API

Owner: Lead Architect. Date:2026-12-06. Status: design selected; implementation
starts after Phase1 corpus/backend review gate. E-001 explicitly approved by human.

## Context and options

Serde JSON Value alone discards duplicate parser events, spans, lone UTF-16 units
and original number lexemes. A recursive Rust value also has recursive clone/drop
risk at the upstream20k-depth test scale. Reimplementing isolated pillar models
would duplicate parsing/repair and break format/tree correspondence.

Selected: one iterative recovering parser builds an ordered, flat syntax arena and
an event sequence. The event projection reproduces PrettySink, including duplicate
keys/order and root-comma quirks. A separate flat semantic value projection applies
later-wins duplicate semantics and JavaScript own-key enumeration, with E-001 own
properties. Arrays are ordered. No recursive Rust value tree or global mutable cache.
Alternatives rejected: serde_json as complete model, fully duplicated parser/formatter,
recursive enums, frontend line tables as the sole long-term semantic representation.

Revised by D-007: events and tokens are not stored. The event order is replayed from the
arena, and callers that want tokens call `tokenize_utf16`.

## Ownership, strings, numbers, spans

`Document` owns source UTF-16 units, coordinate source after escaped-document
preparation, flat nodes and repairs. `JsString` owns Box<[u16]>, preserving
isolated surrogates; strict UTF-8 conversion is fallible, lossy display is explicit.
String-input and UTF-16 input APIs coexist; bytes take explicit strict/replacement
policy. No filesystem/network/process/thread/global state in jsonbro-core.

`NodeId` is an opaque document-local checked index. A `NodeRef` borrows its Document.
IDs are meaningful only with their originating document; do not promise cross-edit
stability or same-index foreign-document detection. Invalid/out-of-bounds IDs return
CoreError. Frontend document handles stay frontend-owned. Ordered adjacency is stored
as next sibling with parent and direct count, avoiding subtree copies. A container's
first child directly follows it (D-013).

`Span` is half-open UTF-16 in an explicit Original or Prepared coordinate space.
UTF-8 conversion is available only for representable source boundaries, returns
None/error at surrogate interiors. Repairs retain exact upstream UTF-16 line/column,
length and diagnostic order; do not clamp synthetic EOF spans. Tokens retain spans
and lexemes. Original source mapping of newly created nodes is optional/synthetic;
escaped-preparation mapping is never fabricated. Formatted line spans are separate.

Numbers use f64 and retain raw lexemes separately. Scalar semantic equality uses JS
number equality (-0==0). Printing uses ryu-js ECMAScript spelling, nonfinite repaired
as source specifies. JSON string encoding handles individual UTF-16 units and escapes
unpaired surrogates. Value projection sorts canonical JS integer-index keys before
insertion-ordered other keys; duplicate assignment retains first slot/later value.
All prototype-sensitive keys remain ordinary own data under approved E-001.

## Initial public surface and modules

- text: JsString, explicit UTF16/UTF8 conversions and JSON spelling.
- error: CoreError and ResourceLimit with typed input/config/node/path/patch errors.
- source: CoordinateSpace, Span, source line/position queries.
- document: Document, checked NodeId/NodeRef, NodeKind, ParseOptions/ParsedDocument,
  Token/Repair records and Limits. Parse entry points accept strings/UTF16/bytes.
- format: FormatOptions/Layout, pretty formatting and separate compact mode.
- model: formatted LineId, tree/path/copy/fold/window queries, graph topology.
- value: flat owned semantic Value, no exposed raw arena as a stable wire contract.
- search: SearchOptions/Scope/results; ECMAScript regex backend and code-unit offsets.
- diff: DiffOptions, PathSegment, Change, DiffOperation; original coordinate anchors.
- patch: typed validation and original-based ordered selective application.
- input: explicit record parsing for JSONL/NDJSON as a new mandated API; default
  parse keeps reference single-root behaviour. No filename or extension side effects.

Only implemented APIs are exported. Foundation defines concrete public data types and
signatures before feature agents; no panicking placeholders or unsupported-success stubs.
Serializable transfer data uses serde, while internal adjacency/storage stays private.
Process I/O and oracle transport live in test support and a Cargo example (D-006).

## Resource policy

Configurable checked limits: input64Mi UTF-16 units, nodes10,000,000 (D-011),
depth65,535, tokens40,000,000 (D-011), repairs2,000,000 (D-007), formatted output128Mi UTF-16 units.
These are engineering safety defaults, not upstream limits; document them explicitly.
They cover the planned12MB/~1M-node workload without claiming arbitrary-scale safety.
All counts/arithmetic checked; allocations use fallible reservation where practical.
No claim to prevent every allocator exhaustion. Output bounds matter because pretty
indentation is quadratic in depth. Byte ingress additionally checks byte allocation.
Regular expressions stop at a work limit (D-010).
Alignment budget preserves source trimmed product/default, while checked resource
limits separately cap allocations/work; budget alone never claims whole-diff bounds.

## Formatting/input extensions absent from upstream

Compact formatting emits the same parser events/string/number spelling with no
optional spaces/newlines; do not stringify a deduplicated value. Pretty remains
byte-compatible, including root-comma anomalies. Explicit JSONL mode parses each
nonblank LF/CRLF-delimited record independently; blank lines omitted, per-record
repairs and line-relative spans plus input base offsets returned. A raw CR inside a
record retains parser semantics. Multi-record mode must be requested, never inferred
from extension. Tests verify these new contracts separately; no upstream parity claim.

## Verification and tradeoffs

Existing40 goldens remain reference evidence; E-001 approved expectations live under
tests/deviations and are not rewritten goldens. Corpus integrator accounts for113
analyst candidates including errors/frontend boundaries. Flat arena avoids recursive
drop; syntax + semantic projection costs memory, measured before optimising. A first
implementation may materialise projection for diff; optimise only after evidence.
Numeric formatting/string/search backend probes and wasm build precede API sign-off.
Native CI Linux/macOS/Windows and wasm build start in M0. Runtime WASM tests later;
compilation alone is not runtime proof. Independent verifier never implements a
feature it verifies. No P0 discrepancy may be carried into dependent milestones.
