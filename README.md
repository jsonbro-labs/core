# JSONBro Core

The shared Rust processing engine for JSONBro Labs is being migrated from the
original TypeScript extension. Production frontends are outside this repository's
migration scope. This branch is work in progress; no engine compatibility or
performance claim is made until the verification gates pass.

- [Migration plan](docs/migration/PLAN.md)
- [Behavioural analysis](docs/migration/ANALYSIS.md)
- [Verification evidence](docs/migration/VERIFICATION.md)
- [Session recovery](docs/migration/HANDOFF.md)
- [Complete mandate](docs/migration/CHARTER.md)
- [Usage monitor](tools/codex/README.md)

Reference: JSONBro `develop`, commit
`4fa38f00ea70917bcb5e467ace4509f5bf44befb`. The original repository is read-only.
MIT licence assumed in accordance with the mandate; human confirmation remains open.

## Development foundation

Rust1.93+ (CI validates1.93.1 and stable). The workspace currently provides UTF-16
strings/JSON spelling, typed limits/errors, source/token/repair/node/diff data types
and private flat arena ownership. Parsing and downstream features are in progress.

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p jsonbro-core --target wasm32-unknown-unknown
cargo run -p jsonbro-cli -- quote 'hello'
```

[Architecture](docs/architecture/0001-engine-design.md) and
[feature API contract](docs/architecture/API.md) document coordinates, limits and
module ownership. E-001 own-property semantics are approved; original oracle outputs
remain intact. Do not equate foundation builds with completed parsing or parity.
