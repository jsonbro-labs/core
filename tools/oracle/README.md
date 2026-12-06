# Pinned behavioural oracle

The oracle bundles and directly imports pure TypeScript functions from the external
read-only upstream checkout at `upstream.json`'s exact SHA. It refuses a mismatched
commit or dirty tracked upstream files. No reference source files are edited/copied.
MIT provenance and copyright: see root LICENSE and pinned upstream repository.

```sh
npm ci --prefix tools/oracle --ignore-scripts
npm test --prefix tools/oracle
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
diff, patch. `options` map to actual upstream options; strict diff ignores right-only
additions. Text `oldInput`/`newInput` use upstream recovery; provided `oldValue`/
`newValue` use strict JSON transport semantics. This distinction matters for
`__proto__`: ValueSink treats it differently from JSON.parse. `select` lists diff
indices, retaining order. Search invalid regex/upstream exceptions fail the command.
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

`tests/fixtures/*/*.json` files with a `request` are executable; root analyst candidate
lists are evidence awaiting lead integration, not silently counted as coverage.
The generator writes matching `tests/golden/` paths. `--check` compares byte for byte
without writing. Goldens record feature IDs and pinned SHA. Review intentional
golden changes against upstream evidence; never rewrite them to hide a Rust failure.

Current 40 fixtures are an initial corpus, not complete feature coverage. Full P0
coverage, large deterministic fixtures, resource limits and the analysis gate are
still pending. No source-to-original-node span claim: upstream nodes index formatted
lines; diagnostic/token positions use JavaScript UTF-16, despite a misleading byte
offset comment in the original diagnostics interface.
