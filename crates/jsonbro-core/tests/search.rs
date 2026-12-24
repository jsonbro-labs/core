//! Searching a formatted document: scopes, positions, limits.
//!
//! `tests/golden.rs` and `tools/verify/differential.mjs` compare whole results with the
//! reference. These are the parts of the contract it does not have, or that are easy to
//! lose.

use jsonbro_core::{
    format, parse, CoreError, FormatOptions, FormattedDocument, JsString, ParseOptions, Resource,
    ResourceLimit, SearchOptions, SearchScope,
};

fn document(input: &str) -> FormattedDocument {
    let parsed = parse(input, &ParseOptions::default()).unwrap();
    format(&parsed, &FormatOptions::default()).unwrap()
}
fn options(scope: SearchScope) -> SearchOptions {
    SearchOptions {
        scope,
        ..SearchOptions::default()
    }
}
fn regex() -> SearchOptions {
    SearchOptions {
        regex: true,
        ..SearchOptions::default()
    }
}
/// Matches as (line, start, end).
fn search(input: &str, term: &str, options: &SearchOptions) -> Vec<(usize, usize, usize)> {
    let result = document(input).search(&term.into(), options).unwrap();
    assert!(!result.truncated);
    let matches = result.matches.into_iter();
    matches
        .map(|found| (found.line, found.range.start, found.range.end))
        .collect()
}

#[test]
fn a_scope_takes_only_matches_inside_one_name_or_value() {
    let input = r#"{"true": true, "a\"b": "true: 1", "n": [-1.5e+30, null, false], "e": "\\"}"#;
    let within = |term, scope| search(input, term, &options(scope));
    assert_eq!(within("true", SearchScope::Keys), [(1, 3, 7)]);
    assert_eq!(
        within("true", SearchScope::Values),
        [(1, 10, 14), (2, 11, 15)]
    );
    assert_eq!(within("true", SearchScope::All).len(), 3);
    // Quotes belong to what they enclose; brackets, colons and commas to nothing.
    assert_eq!(within("\"n\"", SearchScope::Keys), [(3, 2, 5)]);
    assert_eq!(within("\"n\":", SearchScope::Keys), []);
    assert_eq!(within("\"n\":", SearchScope::All), [(3, 2, 6)]);
    assert_eq!(within("-1.5e+30", SearchScope::Values), [(4, 4, 12)]);
    assert_eq!(within("-1.5e+30,", SearchScope::Values), []);
    assert_eq!(within("]", SearchScope::Values), []);
    let quotes = r#"["a\", 1", 2]"#;
    let found = search(quotes, r#"a\", 1""#, &options(SearchScope::Values));
    assert_eq!(found, [(1, 3, 10)]);
    assert_eq!(within("\\\\\"", SearchScope::Values), [(8, 8, 11)]);
}

#[test]
fn matches_do_not_overlap_or_cross_lines() {
    let found = |term, options: &SearchOptions| search(r#"["aaaaa", "abababc"]"#, term, options);
    assert_eq!(found("aa", &regex()), [(1, 3, 5), (1, 5, 7)]);
    assert_eq!(
        found("aa", &SearchOptions::default()),
        found("aa", &regex())
    );
    // After a mismatch, what matched so far may still be the start of a match.
    assert_eq!(found("ababc", &SearchOptions::default()), [(2, 5, 10)]);
    assert_eq!(found("\\s+", &regex()), [(1, 0, 2), (2, 0, 2)]);
    assert_eq!(found(",[^]*", &regex()), [(1, 9, 10)]);
    // The bracket that closes a container is on a line of its own.
    assert_eq!(found("]", &SearchOptions::default()), [(3, 0, 1)]);
    assert_eq!(found("", &SearchOptions::default()), []);
    assert_eq!(found("(?=a)|$", &regex()), []);
}

/// As in the reference, which searches in the lowercase line.
#[test]
fn positions_count_in_the_lowercase_line_for_plain_text() {
    let input = "\"İİa\"";
    assert_eq!(search(input, "A", &SearchOptions::default()), [(0, 5, 6)]);
    assert_eq!(search(input, "A", &regex()), [(0, 3, 4)]);
    // Only a sigma that ends a word becomes the other one.
    let sigmas = "\"ΑΣ ΣΑ\"";
    assert_eq!(search(sigmas, "ς", &SearchOptions::default()), [(0, 2, 3)]);
    assert_eq!(search(sigmas, "ασ", &SearchOptions::default()), []);
    assert_eq!(
        search(sigmas, "ς", &regex()),
        [(0, 2, 3), (0, 4, 5)],
        "a regular expression compares letter by letter"
    );
}

/// The formatter writes an isolated surrogate as an escape, so none is left to find.
#[test]
fn a_term_may_hold_isolated_surrogates() {
    let document = document("\"\\ud800\u{fffd}Σ\"");
    let found = |units: &[u16]| {
        let term = JsString::from_units(units.to_vec());
        let result = document.search(&term, &SearchOptions::default()).unwrap();
        result.matches.len()
    };
    let (replacement, sigma) = (0xfffd, 0x3a3);
    assert_eq!(found(&[0xd800]), 0);
    assert_eq!(found(&[replacement, sigma]), 1);
    assert_eq!(
        found(&[0xd800, sigma]),
        0,
        "it is not a replacement character"
    );
}

#[test]
fn matches_are_counted_up_to_a_limit_after_the_scope() {
    let numbers = document(&format!("[{}]", vec!["1"; 50_000].join(",")));
    let count = |scope| {
        let result = numbers.search(&"1".into(), &options(scope)).unwrap();
        (result.matches.len(), result.truncated)
    };
    // Reaching the limit is reported even when nothing is left, as in the reference.
    assert_eq!(count(SearchScope::Values), (50_000, true));
    assert_eq!(count(SearchScope::Keys), (0, false));
    for (max_matches, expected) in [(0, 0), (1, 1), (49_999, 49_999)] {
        let options = SearchOptions {
            max_matches,
            ..SearchOptions::default()
        };
        let result = numbers.search(&"1".into(), &options).unwrap();
        assert_eq!((result.matches.len(), result.truncated), (expected, true));
    }
}

#[test]
fn a_regular_expression_can_fail_and_plain_text_cannot() {
    let long = document(&format!(
        "[{0}, {0}]",
        format_args!("\"{}\"", "a".repeat(100))
    ));
    let search = |term: &str, regex, max_work| {
        let options = SearchOptions {
            regex,
            max_work,
            ..SearchOptions::default()
        };
        let result = long.search(&term.into(), &options);
        result.map(|result| result.matches.len())
    };
    let invalid = CoreError::InvalidPattern("Unterminated group".into());
    assert_eq!(search("(", true, 1000), Err(invalid));
    assert_eq!(search("(", false, 0), Ok(0));
    assert_eq!(search("a", false, 0), Ok(200));
    let limit = CoreError::Limit(ResourceLimit {
        resource: Resource::Work,
        limit: 1_000_000,
        requested: Some(1_000_001),
    });
    assert_eq!(search("(a+)+b", true, 1_000_000), Err(limit));
    // The limit holds for all lines together.
    assert_eq!(search("a", true, 1000), Ok(200));
    assert!(search("a", true, 300).is_err());
}
