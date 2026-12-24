//! Every pinned oracle golden for an implemented operation must match exactly.

#[path = "support/wire.rs"]
mod wire;

use serde::Deserialize;
use serde_json::Value as Json;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Fixture {
    request: Option<wire::Request>,
}

fn fixtures(directory: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            fixtures(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Goldens in which the reference compares inherited properties, or loses `__proto__`.
/// E-001 replaces them: `tests/diff.rs` checks its results.
const INHERITED: [&str; 5] = [
    "candidates/c/c-inherited-tostring",
    "candidates/c/c-prototype-direct-value",
    "candidates/c/c-prototype-text-parser",
    "patch/inherited-name",
    "patch/prototype-pollution",
];

/// Goldens in which the reference rounds a number, or replaces `1e400` by null. E-004 keeps
/// it: `tests/numbers.rs` checks its results.
const LONG_NUMBERS: [&str; 5] = [
    "candidates/a/a-nonfinite",
    "candidates/c/c-overflow-tokenizer",
    "candidates/c/c-rounded-integer",
    "parse/large-integer",
    "parse/overflow",
];

/// Golden values holding a prototype observe behaviour E-001 deliberately drops.
fn observes_prototype(golden: &Json) -> bool {
    golden["value"]
        .as_array()
        .is_some_and(|nodes| nodes.iter().any(|node| node.get("prototype").is_some()))
}

/// E-002, approved: a line that is missing or only closes a bracket is an error in
/// Rust. The reference answers with a wrong path and a number spelled `}`.
/// Every line this fixture asks about is one of those.
fn expect_refusals(expected: &mut Json) {
    for (part, field) in [
        ("nodeQueries", "result"),
        ("linePaths", "path_utf16"),
        ("subtrees", "result"),
    ] {
        for query in expected[part].as_array_mut().unwrap() {
            query[field] = "no node".into();
        }
    }
}

#[test]
fn implemented_operations_match_the_pinned_reference() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests");
    let root = tests.join("fixtures");
    let mut paths = Vec::new();
    fixtures(&root, &mut paths);
    paths.sort();
    let (mut compared, mut deviations) = (0, Vec::new());
    for path in paths {
        let text = std::fs::read_to_string(&path).unwrap();
        // Analyst case lists are arrays without a request of their own.
        let Ok(Fixture {
            request: Some(request),
        }) = serde_json::from_str(&text)
        else {
            continue;
        };
        let Some(actual) = wire::execute(&request) else {
            continue;
        };
        let name = path.strip_prefix(&root).unwrap();
        let golden = std::fs::read_to_string(tests.join("golden").join(name)).unwrap();
        let mut golden: Json = serde_json::from_str(&golden).unwrap();
        let mut expected = golden["result"].take();
        let mut actual = actual.unwrap();
        // The reference's answer for hand-made changes repeats the request.
        if request.op == "apply" {
            expected.as_object_mut().unwrap().remove("diffs");
        }
        let id = name.with_extension("").to_string_lossy().replace('\\', "/");
        if INHERITED.contains(&id.as_str()) || LONG_NUMBERS.contains(&id.as_str()) {
            deviations.push(id);
            continue;
        }
        if observes_prototype(&expected) {
            deviations.push(id);
            expected["value"] = Json::Null;
            actual["value"] = Json::Null;
        }
        if name.ends_with("B-invalid-and-closer-characterisation.json") {
            expect_refusals(&mut expected);
        }
        if name.ends_with("a-number-semantics.json") {
            // E-004 again, in one of its many numbers.
            let rounded = expected["value"][1]["spelling"].take();
            assert_eq!(rounded, "9007199254740992");
            expected["value"][1]["spelling"] = "9007199254740993".into();
        }
        assert_eq!(actual, expected, "{}", name.display());
        compared += 1;
    }
    // 45 parse, 11 format, 2 tokenize, 8 document-model, 2 fold-model, 2 tree,
    // 2 graph-model, 1 graph, 26 diff, 7 patch, 4 apply, 16 search. Alignment goldens are read in
    // src/align.rs, and two hand-made anchors that are not positions cannot be written.
    assert_eq!(compared, 126);
    // Checked against E-001 in tests/parsing.rs, and the inherited ones in tests/diff.rs.
    let values = ["candidates/a/a-prototype-key", "parse/prototype-value-sink"];
    let mut known = [&values[..], &INHERITED, &LONG_NUMBERS].concat();
    known.sort_unstable();
    assert_eq!(deviations, known);
}
