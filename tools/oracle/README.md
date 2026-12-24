# Pinned behavioural oracle

The oracle bundles and directly imports pure TypeScript functions from the external
read-only upstream checkout at `upstream.json`'s exact SHA. It refuses a mismatched
commit or dirty tracked upstream files. No reference source files are edited/copied.
MIT provenance and copyright: see root LICENSE and pinned upstream repository.

```sh
npm ci --prefix tools/oracle --ignore-scripts
npm test --prefix tools/oracle
node tools/oracle/candidates.mjs
node tools/oracle/candidates.mjs --check
npm run generate --prefix tools/oracle
node tools/oracle/generate.mjs --check
printf '%s' '{"op":"format","input":"{a: True}"}' | node tools/oracle/oracle.mjs
```

Default upstream location: sibling `../JSONBro`; override `JSONBRO_UPSTREAM`.
Every CLI invocation runs one request in a fresh Node process. The fixture generator
also uses one process per case, preventing an upstream prototype-pollution defect
from contaminating later results. The module execute function itself is not a
sandbox: do not call it repeatedly on hostile patch cases in a shared process.
The oracle is local verification tooling, never part of the portable Rust crate.

Supported operations: parse, tokenize, format, search, tree, graph topology, align,
diff, patch, raw apply, document-model, fold-model and graph-model. `options` map to actual upstream options; strict diff ignores right-only
additions. Text `oldInput`/`newInput` use upstream recovery; provided `oldValue`/
`newValue` use strict JSON transport semantics. This distinction matters for
`__proto__`: ValueSink treats it differently from JSON.parse. `select` lists diff
indices, retaining order. Search invalid regex/upstream exceptions fail the command by default. A fixture may
explicitly request `captureError: true`; its result then has `error.type` (source
constructor name) and `error.message_utf16`, without a host stack/path. The
generator requires the declared `expectError.type`; a missing expected exception
fails generation. Error message text is pinned in the golden, so a Node/V8 message
change is reviewed rather than silently normalised.
Unsupported operations return an explicit result and exit 2. Generation failures
exit nonzero; generation never obtains expectations from Rust.

Wire format version 1 (provisional until architecture gate): parsed/diff values are
flat typed node arrays, root index 0, with child indices in entries. Object entries
are `[keyUtf16, childIndex]`, array entries are child indices. A custom local
prototype is a separate `prototype` node index (or null for a null prototype),
so ValueSink __proto__ behaviour is observed rather than silently discarded. String values use UTF-16
code-unit arrays; numbers use JavaScript spelling, distinguishing -0 and Infinity.
Undefined/functions have type tags (not executable content). Diagnostic messages,
paths and decoded node keys also use code-unit arrays so lone surrogates survive
strict JSON tooling. Normal formatted text remains JSON strings containing escaped
surrogates. Graph projection omits x/y/width/height/pixel edge paths; topology, depth,
collapse/expand metadata and traversal budget remain. No geometry parity claim.

`tests/fixtures/**/*.json` files with a `request` are executable. Root analyst lists
remain immutable input evidence. `candidates.mjs` deterministically maps all113
candidates into `tests/fixtures/candidates/{a,b,c}/`; its `--check` detects mapping
drift. Each mapped fixture identifies its analyst source and classification. Eight
frontend exclusions have a reason and no request/golden; the generator counts them
explicitly and rejects unclassified candidate files. Two model fixtures declare
partial query coverage. See `docs/migration/CORPUS_REPORT.md` for the case ledger.
The generator writes matching `tests/golden/` paths. `--check` compares byte for byte
without writing. Goldens record feature IDs and pinned SHA. Review intentional
golden changes against upstream evidence; never rewrite them to hide a Rust failure.

The corpus has145 executable fixtures: the original40 plus105 analyst candidate
executions, including one expected error. This remains incomplete feature coverage.
Full P0
coverage, large deterministic fixtures, resource limits and the analysis gate are
still pending. No source-to-original-node span claim: upstream nodes index formatted
lines; diagnostic/token positions use JavaScript UTF-16, despite a misleading byte
offset comment in the original diagnostics interface.


Additional request details:

- `strictMode` is the fourth positional argument of upstream `compareJson`.
  Explicit `strictMode: false` wins over `options.strictMode: true`, which source
  ignores as an options property. For compatibility with the original40 harness
  requests only, an absent top-level strictMode falls back to options.strictMode.
  New analyst fixtures always pass the positional flag explicitly. `path` supplies
  the initial prefix, preserving upstream key-kind treatment.
- `apply` receives `original` and hand-built `diffs` without recomparison. `patch`
  compares first; `select` keeps caller index order, including repeated indices.
  All execution remains in fresh child processes, including prototype candidates.
  Human-approved E-001 changes Rust behavior only; oracle source semantics and
  inherited/prototype observations remain intact.
- `document-model` queries direct `LineTable.serialize`, `nodeAt`, `lineForPath`,
  `pathForLine`, `subtreeText` and optionally `parseJson` semantic value/diagnostics.
  Invalid-line observations are retained, including fabricated upstream node data.
  `queries.copyPaths` reports node previews and property-preserving subtrees; it
  does not invoke clipboard or the private visual-view value-prefix stripper.
  Display-path formatting in visual-view remains an explicit partial-coverage gap.
- `fold-model` executes observe/togglePath/exposePath/collapseBelowDepth/collapseAll/
  expandAll against upstream FoldState. Each action reports visible lines, reverse
  row map, collapsed flags, foldHiding, hidden-range count and optional visible-row
  window (`from` inclusive, `to` exclusive; clamped to visible count).
- `graph-model` runs actual layoutGraph for each options.budgets value, preserving
  metadata/order/truncation and optional depthThatFits; pixel geometry is excluded.

Selection UI and trim/empty/maxDocumentSize orchestration live in DOM DiffView,
not exported pure JSONDiff. Those eight candidates remain explicit exclusions,
with no fabricated core goldens or assertion that raw compare enforces those limits.
