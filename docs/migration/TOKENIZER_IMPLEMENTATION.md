# M1-T1 tokenizer implementation report

1. Task and role: M1-T1 bounded tokenizer implementer, F-PARSE-001 lexical
   scanning and F-REPAIR-001 lexical diagnostics. Reference upstream commit
   `4fa38f00ea70917bcb5e467ace4509f5bf44befb`, tokenizer.ts and diagnostics.ts.
   This is implementation evidence, not independent verification or M1 sign-off.
2. Completed: iterative UTF-16 scanner; punctuation, strings/escapes, greedy
   decimal scanning, words/keywords, unknown code units, whitespace/comments,
   exact lexical messages and emission order, line starts, typed input/token/
   repair bounds, public whole-input scan including EOF. The incremental Scanner
   supports parser lookahead without scanning ignored trailing content.
3. Files owned: `crates/jsonbro-core/src/tokenizer.rs` (implementation and 15
   inline tests), this report. Lead separately integrated module/exports and CLI.
   No foundational types, tracked upstream files, commits or branches changed by
   this implementer.
4. Decisions: tokens and diagnostic positions use Original UTF-16 coordinates;
   arbitrary/lone surrogate units remain lossless. EOF counts toward max_tokens.
   Lexical repairs remain in emission order, including opening-quote warnings
   emitted after invalid escapes; parser sorting is a later responsibility.
   LF alone updates lines, including escaped LF; raw LF terminates strings before
   consumption. Bare words duplicate decoded/raw strings through fallible copies.
   Decimal conversion uses Rust f64 parsing over the source decimal alphabet;
   diagnostic number interpolation uses existing ryu-js ECMAScript spelling.
   Vec/String growth uses try_reserve/try_reserve_exact; allocation failure maps
   to CoreError::Allocation without claiming control of all runtime allocation.
5. Tests executed: `cargo test -p jsonbro-core tokenizer -- --nocapture` passed;
   `cargo clippy -p jsonbro-core --all-targets -- -D warnings` passed. File formatted
   with rustfmt. Tests cover exact diagnostic messages/spans/positions, full escape
   set and invalid unicode, raw/escaped isolated surrogates, raw controls and LF
   recovery, comment EOF/CRLF, signed zero/rounding/exponent spelling, malformed
   greedy numbers, keywords/unknown units, all three limit boundaries and partial
   scanner consumption. A deterministic 128-case arbitrary UTF-16 generated test
   checks progress, monotonic source ranges, EOF and line/diagnostic consistency.
6. Final counts: 15 passed, 0 failed, 0 ignored; 2 unrelated foundation tests were
   filtered by the focused command. Initial compile found a test slice-borrow
   mistake; next run found a manually counted comment fixture length off by one.
   Both test-only issues corrected before the final passing run. No scanner code
   correction was needed for these failures.
7. Discrepancies: none identified against the inspected lexical source. Preserve
   its quirks: unknown escapes drop slash; invalid unicode keeps `u` and subsequent
   text, Unicode whitespace/BOM become words, malformed numeric runs become null,
   and comment diagnostics use their opener position after scanning all lines.
   Approved bounded failures are additional API resource policy, not source parity
   for inputs exceeding configured limits.
8. Limitations: no parser, escaped-document preparation, parser diagnostics/sort,
   formatter, fuzz campaign, benchmark, CI or WASM runtime result is claimed here.
   Generated tests are finite property evidence, not proof. Independent differential
   verification remains required. Scanner methods return errors without a retry/
   rollback guarantee; discard the scanner after a controlled failure.
9. Open questions: none blocking tokenizer integration. Future parser may add
   accessors for current offset or borrowed diagnostics as an actual consumer
   needs them; existing methods are new, next_token, report, position_at and
   into_parts. Scanner report shares the lexical max_repairs counter.
10. Next action: Lead review the implementation and CLI transport, then have a
    distinct verifier compare pinned-oracle tokens/diagnostics/line maps. Retain
    quota-aware scope; do not begin parser work as part of this bounded task.
