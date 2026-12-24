# Changelog

<!-- One line per item: this text becomes the GitHub release, which shows every line break. -->
What changed in each release of `jsonbro-core`. Versions follow
[semantic versioning](https://semver.org). Until 1.0, a new middle number may need changes
in your code, and a new last number doesn't.

## [Unreleased]

## [0.1.0] - 2026-12-25

The first numbered release. It is the engine that JSONBro for VS Code 3.0.0 runs on.

### Added

- **Format:** `parse` reads JSON as people write it and reports each repair with a kind, a message and a position. `format` indents it, `minify` puts it on one line, and `parse_records` reads one document per line.
- **Picture:** each formatted line is a node of a tree, with a type, a path and children. `Folds` keeps what is open and closed, and draws the same view as a graph. `line_tokens` gives the parts of a line, for colouring.
- **Search:** plain text or a JavaScript regular expression, in keys, values or both.
- **Compare:** `compare` lists the structural differences between two documents, and `apply` makes any selection of them.
- Long numbers keep the digits they were written with.
- Limits on input, depth, nodes and work, with a typed error past each.
- Builds natively and for WebAssembly, on Rust 1.93 or newer.

[Unreleased]: https://github.com/jsonbro-labs/core/compare/v0.1.0...develop
[0.1.0]: https://github.com/jsonbro-labs/core/releases/tag/v0.1.0
