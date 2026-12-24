//! Expected matches and reasons are what Node 24.2 gives for the same pattern.

use super::*;
use crate::{CoreError, Resource, ResourceLimit};

type Case<'a> = (&'a str, bool, &'a str, &'a [(usize, usize)]);

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}
fn compile(pattern: &str, ignore_case: bool) -> Result<Regex, CoreError> {
    Regex::new(&units(pattern), ignore_case)
}
fn matches(
    pattern: &str,
    ignore_case: bool,
    text: &str,
    limit: usize,
) -> Result<Vec<(usize, usize)>, CoreError> {
    let regex = compile(pattern, ignore_case)?;
    let mut matcher = Matcher::new(&regex, limit)?;
    let (text, mut from, mut found) = (units(text), 0, Vec::new());
    while let Some(range) = matcher.find(&text, from)? {
        from = range.end.max(range.start + 1);
        if !range.is_empty() {
            found.push((range.start, range.end));
        }
    }
    Ok(found)
}
/// Steps spent on the first match in a text, or on finding none.
fn steps(pattern: &str, text: &str) -> usize {
    let regex = compile(pattern, false).unwrap();
    let mut matcher = Matcher::new(&regex, usize::MAX).unwrap();
    matcher.find(&units(text), 0).unwrap();
    usize::MAX - matcher.left
}
fn limit(resource: Resource, limit: usize) -> CoreError {
    CoreError::Limit(ResourceLimit {
        resource,
        limit,
        requested: Some(limit + 1),
    })
}

#[test]
fn matches_are_those_of_javascript() {
    let cases: &[Case] = &[
        ("a|ab|abc", false, "abc", &[(0, 1)]),
        ("(?:a|ab)(?:c|bcd)$", false, "abcd", &[(0, 4)]),
        ("a{2,3}?b?", false, "aaaab", &[(0, 2), (2, 5)]),
        ("a{,2}", false, "aa{,2}", &[(1, 6)]),
        ("x{0}y", false, "xy", &[(1, 2)]),
        ("(z)((a+)?(b+)?(c))*", false, "zaacbbbcac", &[(0, 10)]),
        ("(?:|a){3}$", false, "aaa", &[(0, 3)]),
        ("((a*)*)*b", false, "aab", &[(0, 3)]),
        ("(a*)+$", false, "baa", &[(1, 3)]),
        ("(?=(a+))a*b\\1", false, "baaabac", &[(3, 6)]),
        ("(?!(a))\\1b", false, "cb", &[(1, 2)]),
        ("(?<=(\\d+)(\\d+))x\\1\\2", false, "1053x1053", &[(4, 9)]),
        ("(?<=\\1(.))b", false, "aab", &[(2, 3)]),
        ("(?<!a)b", false, "abbb", &[(2, 3), (3, 4)]),
        ("(?<n>[^]?\\k<n>[^]{2}){2}", false, "{}_0", &[(0, 4)]),
        ("([^]?(\\1([^]))){2}", false, "abcdef", &[(0, 4), (4, 6)]),
        ("(?:(?<n>a)|(?<n>b))\\k<n>", false, "abba", &[(1, 3)]),
        (
            "(((\\n)(?<m>))|(?<m>(\u{1fb3}))((\\k<m>)))",
            true,
            "\u{1fb3}",
            &[],
        ),
        // What an abandoned attempt changed must not be seen by the next one.
        ("(x+)+?\\1x$", false, "xxx", &[(0, 3)]),
        ("(?:(?=(a))ab|a)\\1c", false, "ac", &[(0, 2)]),
        ("(?:x|(?=(y)))+\\1", false, "xy", &[(0, 1), (1, 2)]),
        ("[^a]", true, "Ab", &[(1, 2)]),
        // How often, and with which groups, something is passed through.
        ("(?:(a)|b)*?c", false, "abacc", &[(0, 4), (4, 5)]),
        ("x{2,4}?y", false, "xxxxxy", &[(1, 6)]),
        ("(?:(?=(a)))?\\1b", false, "bab", &[(0, 1), (2, 3)]),
        ("(?:|x)+y", false, "xxy", &[(0, 3)]),
        ("(?:a|\\b)*b", false, "aab ab", &[(0, 3), (4, 6)]),
        (
            "(?:(?<n>a)|b)(?:c|d)\\k<n>",
            false,
            "adabd",
            &[(0, 3), (3, 5)],
        ),
        ("(?:(a)|b)\\1", false, "aabb", &[(0, 2), (2, 3), (3, 4)]),
        ("[(]\\1(a)", false, "(a", &[(0, 2)]),
        ("[(]\\1", false, "(\u{1}", &[(0, 2)]),
        ("\\s", false, "\u{feff}\u{180e}\u{2003}", &[(0, 1), (2, 3)]),
        ("(?<a\\u200d>x)\\k<a\u{200d}>", false, "xx", &[(0, 2)]),
        ("(?<\\ud835\\udc9c>x)\\k<\u{1d49c}>", false, "xx", &[(0, 2)]),
        ("\\k<n>", false, "k<n>", &[(0, 4)]),
        (
            "\\8\\08\\101\\400\\x4\\u{2}\\c",
            false,
            "8\u{0}8A 0x4uu\\c",
            &[(0, 12)],
        ),
        ("[\\c1\\c_\\c]+", false, "\u{11}\u{1f}\\c", &[(0, 4)]),
        ("[\\d-x-z\\w-]+", false, "5-xyz_", &[(0, 6)]),
        ("[^]", false, "\n", &[(0, 1)]),
        ("[]", false, "a", &[]),
        ("[^\\W]", true, "K\u{17f}\u{212a}k", &[(0, 1), (3, 4)]),
        ("[k-s]+", true, "KkSs\u{212a}\u{17f}", &[(0, 4)]),
        ("\u{df}", true, "\u{1e9e}\u{df}SS", &[(1, 2)]),
        (
            "[\u{b5}]",
            true,
            "\u{3bc}\u{39c}\u{b5}",
            &[(0, 1), (1, 2), (2, 3)],
        ),
        (
            "\u{3c3}",
            true,
            "\u{3a3}\u{3c2}\u{3c3}S",
            &[(0, 1), (1, 2), (2, 3)],
        ),
        ("(\u{3c2})\\1", true, "\u{3c2}\u{3a3}", &[(0, 2)]),
        (
            "\u{130}|\u{131}",
            true,
            "iI\u{130}\u{131}",
            &[(2, 3), (3, 4)],
        ),
        (
            "\u{1c6}",
            true,
            "\u{1c5}\u{1c4}\u{1c6}",
            &[(0, 1), (1, 2), (2, 3)],
        ),
        (".", false, "\u{1f600}\u{2028}", &[(0, 1), (1, 2)]),
        ("\\ude00", false, "\u{1f600}", &[(1, 2)]),
        ("\\b\u{e9}|e\\b", false, "\u{e9} e", &[(2, 3)]),
        ("(?s:.)(?-i:A)", true, "\nA\na", &[(0, 2)]),
        ("^.|.$", false, "a\nb", &[(0, 1), (2, 3)]),
        ("(?m:^.)", false, "a\nb", &[(0, 1), (2, 3)]),
    ];
    for (pattern, ignore_case, text, expected) in cases {
        let found = matches(pattern, *ignore_case, text, 10_000);
        assert_eq!(found.as_deref(), Ok(*expected), "{pattern} on {text:?}");
    }
}

#[test]
fn invalid_patterns_are_refused_with_the_reason_javascript_gives() {
    for (pattern, reason) in [
        ("(", "Unterminated group"),
        ("a)", "Unmatched ')'"),
        ("[a", "Unterminated character class"),
        ("[b-a]", "Range out of order in character class"),
        ("a**", "Nothing to repeat"),
        ("^*", "Nothing to repeat"),
        ("(?<=a)*", "Invalid quantifier"),
        ("(?<=a){2,1}", "numbers out of order in {} quantifier"),
        ("a{2,1}", "numbers out of order in {} quantifier"),
        ("{1}", "Nothing to repeat"),
        ("\\", "\\ at end of pattern"),
        ("[\\", "\\ at end of pattern"),
        ("(?", "Invalid group"),
        ("(?a)", "Invalid group"),
        ("(?<1>a)", "Invalid capture group name"),
        ("(?<a", "Invalid capture group name"),
        ("(?<a>b)(?<a>c)", "Duplicate capture group name"),
        ("(?:(?<n>a)|b)(?<n>c)", "Duplicate capture group name"),
        ("(?<a>)\\k", "Invalid named reference"),
        ("\\k(?<", "Invalid named reference"),
        ("(?<a>)\\k<b>", "Invalid named capture referenced"),
        ("(?<a>)[\\k]", "Invalid escape"),
        ("(?i-i:a)", "Repeated flag in flag group"),
        ("(?-:a)", "Invalid flag group"),
        ("(?i--m:a)", "Multiple dashes in flag group"),
        ("(?i", "Invalid group"),
        ("(?<\\u{110000}>a)", "Invalid Unicode escape"),
    ] {
        let error = compile(pattern, false).unwrap_err();
        assert_eq!(error, CoreError::InvalidPattern(reason.into()), "{pattern}");
    }
}

#[test]
fn isolated_surrogates_are_units_like_any_other() {
    let regex = Regex::new(&[0xd800, 0x2b], true).unwrap();
    let mut matcher = Matcher::new(&regex, 100).unwrap();
    let text = [0x61, 0xd800, 0xd800, 0xdc00];
    assert_eq!(matcher.find(&text, 0), Ok(Some(1..3)));
    assert_eq!(matcher.find(&text, 3), Ok(None));
}

#[test]
fn groups_can_be_nested_up_to_a_limit() {
    for open in ["(", "(?:", "(?=", "(?<!", "(?i:"] {
        let nested = |depth: usize| format!("{}a{}", open.repeat(depth), ")*".repeat(depth));
        let nested = |depth| nested(depth).replace(if open == "(?<!" { "*" } else { "" }, "");
        assert!(compile(&nested(MAX_NESTING), true).is_ok(), "{open}");
        assert_eq!(
            compile(&nested(MAX_NESTING + 1), true).unwrap_err(),
            limit(Resource::Depth, MAX_NESTING)
        );
    }
    assert!(compile(&"()".repeat(32767), false).is_ok());
    for (pattern, reason) in [
        ("()".repeat(32768), "Too many captures"),
        ("a".repeat((1 << 18) + 1), "Regular expression too large"),
    ] {
        let error = compile(&pattern, false).unwrap_err();
        assert_eq!(error, CoreError::InvalidPattern(reason.into()));
    }
}

/// `regress` never answers for the first three. JavaScript, in effect, does not for the
/// two that reach the limit.
#[test]
fn hopeless_patterns_end_at_the_work_limit() {
    let long = "x".repeat(60);
    for (pattern, text, expected) in [
        ("((a*)*)*b", "a", Some(&[][..])),
        ("((\\w*)?,)+;", "\"tags\": \"a,b,c\"", Some(&[])),
        ("(\\s*(\\d*)?,)+$", "1, 2, 3, x", Some(&[])),
        ("(){2000000000}a", "ba", Some(&[(1, 2)])),
        ("(x+)+b", &long, None),
        ("(?=(x|x)*b)", &long, None),
    ] {
        let found = matches(pattern, false, text, 200_000);
        let expected = expected.map(<[_]>::to_vec);
        let expected = expected.ok_or_else(|| limit(Resource::Work, 200_000));
        assert_eq!(found, expected, "{pattern}");
    }
}

/// Work is counted where one step looks at many units, groups or choices.
#[test]
fn long_steps_count_for_what_they_look_at() {
    let long = "x".repeat(1000);
    let same = "()".repeat(1000);
    let shared = "(?<n>y)|".repeat(1000);
    for (long, short, more) in [
        // Units taken at once, compared, or passed over where the pattern cannot begin.
        (steps("x*$", &long), 0, 1000),
        (steps("(?<=^x*)$", &long), 0, 1000),
        (steps("^(x{500})\\1", &long), steps("^(x{500})", &long), 500),
        (steps("y", &long), 0, 1000),
        // Units passed over because `y` could not follow, besides trying every start.
        (
            steps("^x*y", &long),
            steps("^x*$", &long) + steps("^z", &long),
            990,
        ),
        // Choices dropped when a lookaround has matched.
        (
            steps("^(?=(?:x|y)*)", &long),
            steps("^(?:x|y)*", &long),
            1000,
        ),
        // Groups cleared after a match, forgotten for another pass, or sharing a name.
        (steps(&format!("a|{same}"), "a"), steps("a|", "a"), 1000),
        (steps(&format!("(?:x|z{same})+$"), "xx"), 0, 2000),
        (
            steps(&format!("(?:{shared}x)\\k<n>"), "x"),
            steps(&format!("(?:{shared}x)"), "x"),
            1000,
        ),
    ] {
        assert!(long >= short + more, "{long} for {short} and {more}");
    }
}

/// Otherwise ordinary searches for a repetition fail.
#[test]
fn a_reference_counts_only_what_it_compares() {
    let line = "x".repeat(3000);
    // Too long to fit at half of the lengths. The other half would be 3 million.
    assert!(steps("^(x+)\\1$", &line) < 30_000);
    // Different at the first unit, at every length.
    let line: String = ('\u{4e00}'..).take(3000).collect();
    assert!(steps("^(.+)\\1", &line) < 30_000);
}

#[test]
fn a_large_class_is_kept_small() {
    let regex = compile("[\\W]", true).unwrap();
    assert_eq!(regex.sets[0].spare(), 0);
}

#[test]
fn choices_are_kept_up_to_a_limit() {
    let text = "ab".repeat(1 << 22);
    assert_eq!(
        matches("(?:a|b)*c", false, &text, 200_000_000),
        Err(limit(Resource::Work, 1 << 23))
    );
}
