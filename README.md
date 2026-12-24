# JSONBro Core

The shared Rust processing engine for JSONBro Labs, being migrated from the original
TypeScript extension. This repository holds one library crate, `jsonbro-core`, and the
tooling that proves it matches the original. It contains no application: the VS Code
extension, the terminal UI and any web or desktop app live in their own repositories
and depend on this one. See [repository boundaries](docs/architecture/0002-repository-boundaries.md).

Parsing, repair, formatting, search, tree, graph, comparison and patching are implemented and
checked against the extension's engine. Undo history is not included.
[COMPLETION](docs/migration/COMPLETION.md) has the results, the known limits and what is
still missing before the migration is closed.

- [Completion report](docs/migration/COMPLETION.md)
- [Migration plan](docs/migration/PLAN.md)
- [Behavioural analysis](docs/migration/ANALYSIS.md)
- [Verification evidence](docs/migration/VERIFICATION.md)
- [Session recovery](docs/migration/HANDOFF.md)
- [Complete mandate](docs/migration/CHARTER.md)
- [Usage monitor](tools/codex/README.md)

Reference: JSONBro `develop`, commit
`4fa38f00ea70917bcb5e467ace4509f5bf44befb`. The original repository is read-only.
MIT licence assumed in accordance with the mandate; human confirmation remains open.

## Use

```rust
use jsonbro_core::{format, parse, FormatOptions, ParseOptions, SearchOptions};

let document = parse("{name: 'Ada', tags: [1, 2,]}", &ParseOptions::default())?;
let formatted = format(&document, &FormatOptions::default())?;
let found = formatted.search(&"ada".into(), &SearchOptions::default())?;
```

`cargo doc --open` shows where to start for each task, with an example that `cargo test`
runs.

## Development

Rust 1.93+ (CI validates 1.93.1 and stable). Implemented: tokenizer, recovering parser
with repair reports, pretty and compact formatting, value projection, line-delimited
records, tree navigation (nodes, paths, copying, folding), highlighting, the graph model,
comparison, patching and search.

The regular expression engine in `crates/jsonbro-core/src/regex` is derived from
[`regress`](https://github.com/ridiculousfish/regress) 0.12.0, MIT licensed. Its licence is
in that folder and must stay with it.

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p jsonbro-core --target wasm32-unknown-unknown
```

`cargo test` includes every pinned golden for the implemented operations. To compare
with the original TypeScript on generated input (needs Node and a sibling `../JSONBro`
checkout at the pinned commit):

```sh
npm ci --prefix tools/oracle --ignore-scripts
cargo build --release --example oracle_wire
node tools/verify/differential.mjs
```

The WebAssembly build is compared in the same way:

```sh
cargo build --release --example wasm_wire --target wasm32-unknown-unknown
node tools/verify/differential.mjs --wasm
```

Rules that hold for any input are tried for as long as you like, and speed and memory are
measured beside the original:

```sh
cargo run --release --example fuzz -- 60
cargo build --release --example bench
node --expose-gc tools/verify/performance.mjs 12
```

Everything in `examples` is a test harness. It is not built for, or shipped to, anything
that depends on the library.

[Architecture](docs/architecture/0001-engine-design.md) and the
[API contract](docs/architecture/API.md) document coordinates, limits and module ownership.
