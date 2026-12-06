# R-01 — ECMAScript regex and binary64 portability

Architecture research, 2026-12-06. Relevant features: F-SEARCH-001,
F-FORMAT-001, F-PARSE-001 and UTF-16 transport. Reference remains read-only
JSONBro `4fa38f00ea70917bcb5e467ace4509f5bf44befb`. E-001 approval concerns
own-property semantics only; it does not approve any discrepancy below.

## Recommendation

Use `ryu-js = "=1.0.4"` for JavaScript binary64 spelling behind an internal
formatter. It passed the bounded native and WASM probes below. Keep parsed
negative zero in the value model even though its formatted spelling is `0`.
Reject/repair nonfinite input according to the parser contract before JSON
serialization: the library's `format` spells nonfinite values as JavaScript
`String(number)`, not JSON `null`. `format_finite` requires a finite input.

Do **not** accept unmodified `regress 0.12.0` as a completed F-SEARCH-001 backend.
Its UCS-2 representation and lookaround/backreference support are useful, but
four concrete no-`u` case-insensitive mismatches and missing execution budgets
remain. The appropriate integration boundary is a private regex compatibility
module accepting UTF-16 pattern/subject units and returning UTF-16 ranges plus
typed compile/resource errors. The lead retains ownership of public API design.

A bounded follow-on implementation could vendor/pin the backend, fix legacy
canonicalization and class expansion, correct the unsafe-feature issue below,
and add shared fuel/allocation limits through compilation and execution. This
is a proposal, not an implemented or verified fork. Fuel must cover failed
attempts, lookaround subexecution, backreferences and scanning, not just emitted
matches. Input/pattern length limits alone cannot bound backtracking time.
Any new observable rejection/resource policy or error-message change needs its
own decision; E-001 does not authorize it. Keep regex P0 in scope.

## Versions, dependencies and API evidence

`cargo info regress` and `cargo info ryu-js` queried the registry during this task;
the discovered releases were 0.12.0 and 1.0.4. The registry source inspected was
the downloaded release source, not a silently changing Git branch. Probe lock:

| Package | Version | Registry checksum |
|---|---|---|
| regress | 0.12.0 | `32eef8b209c3c1c15dbad02c1f30f9539f00dc7253e0cbcdaae442a50a09d7c1` |
| ryu-js | 1.0.4 | `1f232fd0249f55adbe7f15bee58bbbd3d40708000b84e6482066d2ba599e08a9` |
| memchr | 2.8.4 | `4566d79b1fa17cb1520b5ec00f8d8865b2121b8e2e27a6ebbac504f45d86eb36` |

Probe dependency configuration (no root workspace/config changes):

```toml
[dependencies]
regress = { version = "=0.12.0", default-features = false, features = ["std", "utf16", "prohibit-unsafe"] }
ryu-js = "=1.0.4"
```

The `utf16` feature supplies both UTF-16 and UCS-2 execution. For upstream's
`g`/`gi`, with no `u`, select `find_from_ucs2(&[u16], start)`: a surrogate pair
must be matchable as two units. `find_from_utf16` always decodes pairs, so simply
enabling `utf16` and using that method does not reproduce upstream. Compile
patterns with `Regex::from_unicode(pattern.iter().copied().map(u32::from), flags)`
so lone surrogates and literal astral quantifier semantics also survive. The
`&str` constructors iterate Rust scalar characters instead.

Use explicit `Flags { icase: !match_case, ..Flags::default() }`. Do not set
`unicode`, `unicode_sets`, `multiline` or `dot_all`. `g` is not a stateful flag in
this API; the caller handles the search position and per-line reset. Keep the
whole line when starting from a later position so lookbehind sees preceding
units. Skip empty matches and advance by one code unit; do not slice away the
prefix or advance by Unicode scalar. A start past the input returned no match
in the probe. Ranges from this execution path are code-unit positions, despite
generic Match documentation describing byte offsets.

Source locations in the 0.12.0 release: `src/api.rs:33–90,405–435,501–534`,
`src/exec.rs:44–66`, `src/types.rs:15–23`. Official documentation:
[release API](https://docs.rs/regress/0.12.0/regress/struct.Regex.html),
[release encoding overview](https://docs.rs/crate/regress/0.12.0),
[ryu-js project](https://github.com/boa-dev/ryu-js).

`regress` defaults also include its PikeVM backend; the probe disabled defaults
and explicitly enabled `std` and `utf16`. UCS-2 API source directly constructs
the classical backtracking executor. Removing PikeVM is not a time bound.
Release metadata declares Rust edition 2024 but no rust-version; this task did
not determine the minimum compiler version. `ryu-js` declares Rust 1.71 and is
`no_std`. Licenses are respectively MIT OR Apache-2.0 and Apache-2.0 OR BSL-1.0;
dependency notices must be retained independently of the core's pending MIT choice.

## Actual no-u/gi incompatibilities

All ranges below are UTF-16 half-open ranges. Node v24.2.0 generated the expected
values with `new RegExp(pattern, 'gi')`; regress used the explicit flags/API above.

| Pattern | Subject | Node ranges | regress ranges |
|---|---|---|---|
| `s` | `ſsS` | 1..2, 2..3 | 0..1, 1..2, 2..3 |
| `[a-z]` | `Kſx` | 2..3 | 0..1, 1..2, 2..3 |
| `i` | `İıiI` | 2..3, 3..4 | 1..2, 2..3, 3..4 |
| `\w` | `KſAZ09_` | 2..3 through 6..7 | 0..1 through 6..7 |

Legacy canonicalization must prevent non-ASCII characters from becoming ASCII
through uppercase. Release `src/unicode.rs:143–147,172–193,303–335` uses uppercase
mapping without that exclusion and unfolds its inverse. Class handling in
`src/parse.rs:342–346,845–851` applies Unicode fold expansion without a legacy
mode parameter. Both literal and class paths need attention; correcting only a
single literal special case is insufficient. A literal `k` versus `KkK` passed,
which would have missed the class bug if used as the sole case-folding probe.

This finding does not settle plain search's distinct JavaScript `toLowerCase`
contract or Unicode lowercase expansion/index displacement. Do not reuse regex
canonicalization for that path.

## Recursion, panic and resource evidence

Compilation has a built-in group/lookaround/nested-class depth bound of 256,
and capture-group and loop bounds of 65,535 (`src/types.rs`, checked by parser).
A 300-nested-group pattern returned `Regular expression is too deeply nested`;
the same pattern compiled and matched in Node. This is a separate observable
backend limit, not a demonstrated upstream limit or an approved deviation.

The main matching engine stores backtracking alternatives in a growable Vec.
Lookaround invokes `try_at_pos` recursively via `run_lookaround`
(`src/classicalbacktrack.rs:449–471,628,882–903`), although ordinary alternatives
use an explicit stack. Parser nesting limits reduce recursion depth but do not
prove a safe stack size on every host/WASM engine. Emitter traversal uses an
explicit work stack (`src/emit.rs:214`); this is not a proof that every compile,
optimizer or destruction path is stack-safe.

No public execution fuel, cancellation callback, configurable backtrack-stack
cap, or typed runtime exhaustion result was found in the release API/executor.
The iterator returns matches, not `Result<Match, ResourceError>`. A result limit
of 50,000 cannot interrupt a single expensive attempt. A synchronous portable
caller cannot enforce a wall-clock timeout inside this API without backend
cooperation; native threads/processes are excluded from core. Host worker
termination would be adapter policy and would not solve native core guarantees.
No catastrophic regex was run and no universal time/memory bound is claimed.

`prohibit-unsafe` is **not** a blanket guarantee in this release:
`src/unicode.rs:183–188` selects `unsafe { TO_UPPERCASE.get_unchecked(index) }`
when that feature is enabled, opposite the surrounding checked/unchecked pattern.
This is a source observation, not an observed out-of-bounds execution; the index
comes from a successful table search. Source also contains invariant panics.
The bounded probes did not establish panic-freedom or allocation-failure safety.

Compile error messages differ: `(` returns `Unbalanced parenthesis` from regress;
Node reports its engine-specific invalid-regex/unterminated-group message.
Other probed invalid patterns (`a{3,2}`, `[z-a]`, invalid named backreference)
were rejected by both, with different wording. Preserve the error category and
original oracle evidence; exact engine text is not established portable behavior.
The lead must resolve that contract explicitly rather than claiming exact parity.

## Executed evidence and counts

Toolchain: macOS aarch64, rustc 1.93.1, Node v24.2.0. Isolated Cargo package
`jsonbro-portability-probe` in a temporary directory, outside both repositories.
No changes to upstream tracked files, root Cargo configuration or source.

Latest native run: **41 tests: 37 passed, 4 failed, 0 skipped**. This comprises
38 independent regex tests (34 pass, 4 fail as above), one encoding-mode test,
one compile-depth-limit test and one binary64 formatting test. The depth test
passes by asserting the backend rejection; that does not make the rejection
upstream-compatible. An earlier grouped run stopped its regex test at the first
failure; it is superseded by these independent counts, not added to them.

Passing regex probes covered dot over astral/lone-surrogate subjects, literal
astral patterns/classes/quantifiers, surrogate escapes, lone-surrogate patterns,
positive and negative lookbehind, lookahead with captures, negative lookahead,
ordinary/unmatched/named backreferences, legacy octal and identity escapes,
variable-length lookbehind, empty/zero-width alternatives and code-unit progress,
ASCII case, accented letters, sigma/micro/sharp-S, no-dotall line terminators,
whitespace, no-multiline anchors, lookbehind following an astral pair, and four
invalid-pattern rejections. These are focused cases, not a full ECMAScript suite.

Binary64 test: **2,067 Node String(number) comparisons passed**, including 19
explicit values (both zeros, exponent cutovers, rounded large integer,
subnormal/minimum/maximum values, epsilon, a difficult large decimal and
NaN/infinities) and 2,048 deterministic raw bit patterns. The latter used the
64-bit LCG seed `0x5eed123456789abc`, multiplier `6364136223846793005`, increment
`1442695040888963407`, truncating each step to 64 bits. Node DataView converted
bits to binary64; Rust used `f64::from_bits` and `ryu_js::Buffer::format`.
This checks output spelling, not string-to-binary64 parsing or all finite values.

`cargo build --release --target wasm32-unknown-unknown` succeeded for the same
package/dependency features. Node compiled and instantiated the resulting module
with **zero imports**; an exported function ran all 38 regex comparisons plus the
number/encoding/depth assertions. It returned the same **4 regex mismatches**;
the other assertions completed. This is actual WASM execution evidence, with the
same compatibility failures, not just successful compilation. Browser, Windows,
Linux, native CI, full core tests, fuzzing and performance were not exercised.

Full temporary harness and generated Node expectations remain at
`/var/folders/3j/1hh3fbkn6_z_gxz26vxkkncw0000gn/T/jsonbro-portability-bnm9pm3n`.
This path is ephemeral; the durable minimal reproducer below records the central
API and failure independently. No Rust output was used to generate expectations.

## Minimal reproduction

With the dependency configuration above, this reproduces the no-u case mismatch
and demonstrates UCS-2 positions, lookbehind and JS number formatting:

```rust
use regress::{Flags, Regex};

fn compile(pattern: &[u16], icase: bool) -> Regex {
    Regex::from_unicode(
        pattern.iter().copied().map(u32::from),
        Flags { icase, ..Flags::default() },
    ).unwrap()
}

fn main() {
    let subject: Vec<u16> = "ſsS".encode_utf16().collect();
    let pattern: Vec<u16> = "s".encode_utf16().collect();
    let re = compile(&pattern, true);
    let got: Vec<_> = re.find_from_ucs2(&subject, 0).map(|m| m.range()).collect();
    assert_eq!(got, vec![0..1, 1..2, 2..3]); // actual regress behavior
    // Node Array.from("ſsS".matchAll(/s/gi), m => m.index) is [1, 2].

    let dot = compile(&[b'.' as u16], false);
    let astral = [0xd83d, 0xde00];
    assert_eq!(dot.find_from_ucs2(&astral, 0).next().unwrap().range(), 0..1);
    assert_eq!(dot.find_from_utf16(&astral, 0).next().unwrap().range(), 0..2);

    let behind: Vec<u16> = "(?<=x)y".encode_utf16().collect();
    let line: Vec<u16> = "xyxy".encode_utf16().collect();
    assert_eq!(compile(&behind, false).find_from_ucs2(&line, 1).next().unwrap().range(), 1..2);

    let mut buffer = ryu_js::Buffer::new();
    assert_eq!(buffer.format(-0.0_f64), "0");
    assert_eq!(buffer.format(1e21_f64), "1e+21");
    assert_eq!(buffer.format(1e-6_f64), "0.000001");
    assert_eq!(buffer.format(1e-7_f64), "1e-7");
}
```

## Disposition and next action

R-01 research is complete; dependency integration and independent verification
remain with the lead. Add the four differential cases to the pinned oracle corpus,
adopt the number formatter provisionally, and scope a compatibility/resource
backend task before signing the F-SEARCH gate. Compile-depth/resource/error-text
decisions remain open. No P0 removal or new deviation was approved here.
