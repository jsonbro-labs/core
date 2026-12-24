# JSONBro Core

The shared Rust processing engine for JSONBro Labs, being migrated from the original
TypeScript extension. This repository holds one library crate, `jsonbro-core`, and the
tooling that proves it matches the original. It contains no application: the VS Code
extension, the terminal UI and any web or desktop app live in their own repositories
and depend on this one. See [repository boundaries](docs/architecture/0002-repository-boundaries.md).

The migration is in progress. [PLAN](docs/migration/PLAN.md) lists what is implemented.

- [Migration plan](docs/migration/PLAN.md)
- [Behavioural analysis](docs/migration/ANALYSIS.md)
- [Verification evidence](docs/migration/VERIFICATION.md)
- [Session recovery](docs/migration/HANDOFF.md)
- [Complete mandate](docs/migration/CHARTER.md)
- [Usage monitor](tools/codex/README.md)

Reference: JSONBro `develop`, commit
`4fa38f00ea70917bcb5e467ace4509f5bf44befb`. The original repository is read-only.
MIT licence assumed in accordance with the mandate; human confirmation remains open.

## Development

Rust 1.93+ (CI validates 1.93.1 and stable). Implemented: tokenizer, recovering parser
with repair reports, pretty and compact formatting, value projection, line-delimited
records, tree navigation (nodes, paths, copying, folding), the graph model,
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

`examples/oracle_wire.rs` is a test harness. It is not built for, or shipped to, anything
that depends on the library.

[Architecture](docs/architecture/0001-engine-design.md) and the
[API contract](docs/architecture/API.md) document coordinates, limits and module ownership.
