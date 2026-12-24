# Releasing

A release is a tag, `v` and the version in `Cargo.toml`. Applications depend on the tag, so
once it is pushed it never moves. A mistake is fixed by the next version.

## Choosing the number

| Change | Before 1.0 | From 1.0 |
|---|---|---|
| Code that uses the library has to change | `0.1.0` → `0.2.0` | `1.0.0` → `2.0.0` |
| Something new, and nothing else has to change | `0.1.0` → `0.1.1` | `1.0.0` → `1.1.0` |
| A fix | `0.1.0` → `0.1.1` | `1.0.0` → `1.0.1` |

A new variant of a public enum, such as `RepairKind` or `CoreError`, is in the first row,
because a `match` on it stops compiling. So is a higher minimum version of Rust.

## Making a release

1. In `CHANGELOG.md`, move what is under **Unreleased** to a heading with the new version and
   date, and update the links at the end.
2. Set `version` in `Cargo.toml` and the version in the README's dependency line. Then run
   `cargo check`, which updates `Cargo.lock`.
3. Check that the tag, the version and the changelog agree. This prints the release notes:

   ```sh
   tools/release/notes.sh v0.1.0
   ```

4. Commit to `develop` as `chore(release): v0.1.0`, push, and wait for the checks to pass.
5. Tag that commit and push the tag:

   ```sh
   git tag -a v0.1.0 -m v0.1.0
   git push origin v0.1.0
   ```

The [release workflow](../.github/workflows/release.yml) checks the version again, runs the
tests, builds for WebAssembly, and publishes the GitHub release with the changelog's text.
If it fails, there is a tag without a release. Run it again if the cause was GitHub's. If it
was ours, fix it and release the next version.

## Moving an application to a release

In the application's `Cargo.toml`, name the version and the tag:

```toml
jsonbro-core = { version = "0.1.0", git = "https://github.com/jsonbro-labs/core", tag = "v0.1.0" }
```

Cargo refuses the tag if the crate in it has another version, and `Cargo.lock` still records
the exact commit.

To try a change to the core before it is released, build the application with a local copy.
This changes its `Cargo.lock`, so put that back afterwards:

```sh
cargo build --config 'patch."https://github.com/jsonbro-labs/core".jsonbro-core.path="../core/crates/jsonbro-core"'
```

## crates.io

Not yet: `publish = false` in `crates/jsonbro-core/Cargo.toml` prevents it. The release
workflow already builds the package that would be uploaded. When the time comes, add the MIT
text to that package, remove `publish = false`, and drop `git` and `tag` from the line above.
