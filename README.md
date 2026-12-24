<!-- Its source is images/banner.svg. -->
<p align="center">
  <img src="images/banner.png" alt="JSONBro core. The engine, in Rust. Format it. Picture it. Compare it. A broken line of JSON, and the list of what was repaired in it." width="100%">
</p>

<h1 align="center">JSONBro core</h1>

<p align="center">
  <strong>Format it. Picture it. Compare it.</strong><br>
  The engine behind every JSONBro tool, as a Rust library.
</p>

<p align="center">
  <a href="https://github.com/jsonbro-labs/core/releases"><img src="https://img.shields.io/github/v/release/jsonbro-labs/core?style=for-the-badge&amp;color=1667F2&amp;labelColor=0A192F&amp;label=Version" alt="Latest version"></a>
  <a href="https://github.com/jsonbro-labs/core/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/jsonbro-labs/core/release.yml?style=for-the-badge&amp;logo=githubactions&amp;logoColor=white&amp;label=Release&amp;labelColor=0A192F" alt="Release pipeline status"></a>
  <img src="https://img.shields.io/badge/Rust-%E2%89%A51.93-1667F2?style=for-the-badge&amp;logo=rust&amp;logoColor=white&amp;labelColor=0A192F" alt="Requires Rust 1.93 or newer">
  <img src="https://img.shields.io/badge/WebAssembly-ready-1667F2?style=for-the-badge&amp;logo=webassembly&amp;logoColor=white&amp;labelColor=0A192F" alt="Builds for WebAssembly">
</p>

<p align="center">
  <a href="#getting-started"><strong>Add it to your project →</strong></a>
  &nbsp;·&nbsp;
  <a href="CHANGELOG.md"><strong>See what changed →</strong></a>
</p>

---

## Why a core

An ordinary JSON parser stops at the first wrong quote. That's the right answer for a server, and no help to a person looking at a broken file.

This one **repairs it, tells you what it repaired, and hands you something you can show.**

- **It fixes JSON, it doesn't grade it.** Single quotes, trailing commas, `True`/`None`, unquoted keys, comments, a string that never ends. Every repair except a dropped trailing comma comes back as data, with a kind, a message and a position.
- **It doesn't touch your numbers.** `9007199254740993123` and `1e400` keep their digits instead of being rounded.
- **It's made for big files.** A 12 MB document with 1.2 million values is parsed and formatted in 170 ms on an M4 Mac.
- **It runs anywhere.** No files, no network, no threads, no `unsafe`. The same code builds natively and for WebAssembly.

---

## What it does

### Format

Broken text in, a document and its repairs out. Print it indented, or on one line with `minify`.

```rust
use jsonbro_core::{format, parse, CoreError, FormatOptions, ParseOptions, RepairKind};

let document = parse("{id:42,paid:True,city:'Rome", &ParseOptions::default())?;

let repair = &document.repairs()[3];
assert_eq!(repair.kind, RepairKind::PythonLiteral);
assert_eq!((repair.position.line, repair.position.column), (1, 13));
assert_eq!(repair.message.to_utf8()?, r#""True" is not JSON; read it as true."#);

let formatted = format(&document, &FormatOptions::default())?;
assert_eq!(formatted.into_text().to_utf8()?, r#"{
  "id": 42,
  "paid": true,
  "city": "Rome"
}"#);
Ok::<(), CoreError>(())
```

For `.jsonl` and `.ndjson`, `parse_records` reads one document per line and keeps a fault inside the line it's on.

### Picture

Every formatted line is also a node of a **tree**, with its type, its children and its path. `Folds` remembers what is open and closed, and gives you the same view as a **graph** of nodes and links. Where to draw them is up to you.

```rust
use jsonbro_core::{
    format, format_path, parse, ClosingLines, CoreError, Folds, FormatOptions, Graph, ParseOptions,
};

let document = parse(r#"{"users": [{"name": "Ada"}]}"#, &ParseOptions::default())?;
let formatted = format(&document, &FormatOptions::default())?;

let path = formatted.path_for_line(3)?;
assert_eq!(format_path(&path).to_utf8()?, "$.users[0].name");

let mut folds = Folds::new(&formatted, ClosingLines::Hide)?;
assert_eq!(folds.graph(Graph::DEFAULT_BUDGET)?.nodes.len(), 4);
folds.toggle(1)?; // close "users"
assert_eq!(folds.graph(Graph::DEFAULT_BUDGET)?.nodes.len(), 2);
Ok::<(), CoreError>(())
```

`line_tokens` splits a line into names, values and punctuation, ready to colour.

### Search

Plain text or a JavaScript regular expression, in **keys only**, **values only**, or both. A pattern that would run forever stops with an error instead.

```rust
use jsonbro_core::{
    format, parse, CoreError, FormatOptions, ParseOptions, SearchOptions, SearchScope,
};

let document = parse(r#"{"city": "Rome", "home": "city centre"}"#, &ParseOptions::default())?;
let formatted = format(&document, &FormatOptions::default())?;

let keys = SearchOptions { scope: SearchScope::Keys, ..SearchOptions::default() };
let found = formatted.search(&"city".into(), &keys)?;
assert_eq!(found.matches.len(), 1);
assert_eq!(found.matches[0].line, 1);
Ok::<(), CoreError>(())
```

### Compare

A real structural comparison, not a line diff: reordered keys are not changes, and array elements are matched by content rather than by position. Apply all the changes, or only the ones you want.

```rust
use jsonbro_core::{
    apply, compare, minify, parse, project_value, CoreError, DiffOptions, ParseOptions,
};

let read = |text| project_value(&parse(text, &ParseOptions::default())?);
let old = read(r#"{"id": 1, "city": "Rome", "tags": ["a", "b"]}"#)?;
let new = read(r#"{"tags": ["new", "a", "b"], "city": "Milan", "id": 1}"#)?;

let changes = compare(&old, &new, &DiffOptions::default())?;
assert_eq!(changes.len(), 2); // the city, and one new tag

let merged = apply(&old, &changes[..1])?;
let text = minify(&merged.to_document()?, 1_000)?;
assert_eq!(text.to_utf8()?, r#"{"id":1,"city":"Milan","tags":["a","b"]}"#);
Ok::<(), CoreError>(())
```

---

## Who uses it

| | What it is | Uses the core as |
|---|---|---|
| [**JSONBro for VS Code**](https://github.com/jsonbro-labs/vscode) | A workbench for JSON, inside your editor | WebAssembly |
| [**JSONBro for the terminal**](https://github.com/jsonbro-labs/tui) | The same, in your terminal | Rust dependency |

A repair fixed here is fixed in both. This repository holds the library only, and each application has [its own](docs/architecture/0002-repository-boundaries.md).

---

## Getting started

You need Rust 1.93 or newer. The library isn't on crates.io yet, so name a release of this repository in your `Cargo.toml`:

```toml
[dependencies]
jsonbro-core = { version = "0.1.0", git = "https://github.com/jsonbro-labs/core", tag = "v0.1.0" }
```

Then `cargo doc --open` shows where to start for each task, with an example for each.

For WebAssembly, build your own crate with `--target wasm32-unknown-unknown`. The [extension's engine](https://github.com/jsonbro-labs/vscode/tree/develop/engine) is a small crate that does exactly this.

### Versions

Versions follow [semantic versioning](https://semver.org). Until 1.0 the interface can still change: a new middle number (`0.1` → `0.2`) may need changes in your code, and a new last number (`0.1.0` → `0.1.1`) doesn't. The [changelog](CHANGELOG.md) lists what changed in each release.

---

## Good to know

- **Text is in UTF-16 units**, and so are all positions, as in JavaScript. `JsString` converts to and from UTF-8.
- **Everything has a limit.** Input size, depth, nodes and work are bounded, and going past a bound gives a typed error. The defaults accept 67 million units of text and 10 million values.
- **The whole document is in memory**, about 70 bytes for each value. WebAssembly can't go past 4 GB.
- **Regular expressions are slower than in V8**, some of them ten times in WebAssembly. Plain text search isn't affected.
- Found a bug or want something? [Open an issue](https://github.com/jsonbro-labs/core/issues), with a sample if you can, and without any private data.

<details>
<summary><strong>Speed, beside the TypeScript engine it replaced</strong></summary>

<br>

12 MB and 1.2 million values, native build, median times on an M4 Mac:

| | Rust | TypeScript |
|---|---|---|
| Parse and format | 170 ms | 491 ms |
| Repair and format | 187 ms | 535 ms |
| Compare | 138 ms | 123 ms |
| Apply all changes | 72 ms | 69 ms |
| Search for text | 54 ms | 52 ms |
| Search with a regular expression | 120 ms | 37 ms |

How they were measured is in the [verification evidence](docs/migration/VERIFICATION.md).

</details>

---

## Working on it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p jsonbro-core --target wasm32-unknown-unknown
```

`cargo test` also runs the examples on this page. To publish a version, see [Releasing](docs/RELEASING.md).

<details>
<summary><strong>Comparing with the original, fuzzing and benchmarks</strong></summary>

<br>

The engine began as the TypeScript inside the VS Code extension, and its results are checked against that version: JSONBro at commit `4fa38f00ea70917bcb5e467ace4509f5bf44befb`. To compare the two on generated input you need Node and a sibling `../JSONBro` checkout at that commit:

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

Rules that hold for any input are tried for as long as you like, and speed and memory are measured beside the original:

```sh
cargo run --release --example fuzz -- 60
cargo build --release --example bench
node --expose-gc tools/verify/performance.mjs 12
```

Everything in `examples` is a test harness. It is not built for, or shipped to, anything that depends on the library.

</details>

<details>
<summary><strong>Design and migration records</strong></summary>

<br>

- [Architecture](docs/architecture/0001-engine-design.md) and [API contract](docs/architecture/API.md): coordinates, limits and module ownership
- [Completion report](docs/migration/COMPLETION.md): results, accepted differences and known limits
- [Migration plan](docs/migration/PLAN.md) and its decisions
- [Behavioural analysis](docs/migration/ANALYSIS.md)
- [Verification evidence](docs/migration/VERIFICATION.md)
- [Session recovery](docs/migration/HANDOFF.md)
- [Complete mandate](docs/migration/CHARTER.md)
- [Usage monitor](tools/codex/README.md)

</details>

The regular expression engine in `crates/jsonbro-core/src/regex` is derived from [`regress`](https://github.com/ridiculousfish/regress) 0.12.0, MIT licensed. Its licence is in that folder and must stay with it.

<br>

<p align="center">
  <a href="https://github.com/jsonbro-labs/core">Source</a> ·
  <a href="https://github.com/jsonbro-labs/core/releases">Releases</a> ·
  <a href="https://github.com/jsonbro-labs/core/issues">Issues</a> ·
  <a href="LICENSE">MIT</a>
</p>
