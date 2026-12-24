//! Comparison and patch contracts beyond the pinned goldens: E-001, refusals, limits,
//! selections and cost.

use jsonbro_core::{
    apply, compare, format, format_path, parse, project_value, Change, CoreError, DiffOperation,
    DiffOptions, FormatOptions, NodeKind, ParseOptions, PathSegment, Resource, Scalar, Value,
};
use serde_json::Value as Json;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn value(text: &str) -> Value {
    project_value(&parse(text, &ParseOptions::default()).unwrap()).unwrap()
}
fn text(value: &Value) -> String {
    let document = value.to_document().unwrap();
    let options = FormatOptions::default();
    let formatted = format(&document, &options).unwrap();
    formatted.text().to_utf8().unwrap()
}
fn changes(old: &Value, new: &Value) -> Vec<DiffOperation> {
    compare(old, new, &DiffOptions::default()).unwrap()
}
fn key(name: &str) -> PathSegment {
    name.into()
}

#[test]
fn inherited_names_are_ordinary_data() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/");
    let read = |path: &str| -> Json {
        serde_json::from_str(&std::fs::read_to_string(format!("{root}{path}")).unwrap()).unwrap()
    };
    let approved = read("deviations/e001.json");
    let mut cases: Vec<(&str, Json)> = Vec::new();
    for case in approved["cases"].as_array().unwrap() {
        if let Some(expected) = case.get("expected_diff") {
            cases.push((case["fixture"].as_str().unwrap(), expected.clone()));
        }
    }
    assert_eq!(cases.len(), 2);
    // The same rule for the other goldens that `tests/golden.rs` leaves to this test.
    let marker = r#"[{"type":"added","path":["__proto__"],"kinds":["key"],"newValue":{"analysisCMarker":42}}]"#;
    let removed = r#"[{"type":"removed","path":["toString"],"kinds":["key"],"oldValue":1}]"#;
    for (name, expected) in [
        ("candidates/c/c-inherited-tostring", removed),
        ("candidates/c/c-prototype-direct-value", marker),
        ("candidates/c/c-prototype-text-parser", marker),
    ] {
        cases.push((name, serde_json::from_str(expected).unwrap()));
    }
    for (name, expected) in cases {
        let request = &read(&format!("fixtures/{name}.json"))["request"];
        let side = |input: &str, given: &str| match request[input].as_str() {
            Some(input) => value(input),
            None => value(&request[given].to_string()),
        };
        let old = side("oldInput", "oldValue");
        let new = side("newInput", "newValue");
        let operations = changes(&old, &new);
        let actual = operations.iter().map(|operation| {
            let segment = |s: &PathSegment| s.to_js_string().to_utf8().unwrap();
            let path: Vec<_> = operation.path.iter().map(segment).collect();
            assert!(matches!(operation.path[..], [PathSegment::Key(_)]));
            let json = |value| serde_json::from_str::<Json>(&text(value)).unwrap();
            match &operation.change {
                Change::Added { value, .. } => serde_json::json!({
                    "type": "added", "path": path, "kinds": ["key"], "newValue": json(value)}),
                Change::Removed { old } => serde_json::json!({
                    "type": "removed", "path": path, "kinds": ["key"], "oldValue": json(old)}),
                Change::Modified { .. } => panic!("unexpected {operation:?}"),
            }
        });
        assert_eq!(actual.collect::<Json>(), expected, "{name}");
        assert_eq!(apply(&old, &operations).unwrap(), new, "{name}");
    }
}

#[test]
fn any_selection_applies_to_the_original() {
    let old = value(r#"{"a":[1,2,3],"b":{"x":1,"y":2},"c":[[1,2],[3]]}"#);
    let new = value(r#"{"a":[0,1,3,4],"b":{"y":3,"z":4},"c":[[2],[3,5]]}"#);
    let all = changes(&old, &new);
    assert_eq!(apply(&old, &all).unwrap(), new);
    assert_eq!(apply(&old, []).unwrap(), old);
    for chosen in 0..1u32 << all.len() {
        let picked = |wanted: bool| {
            let bit = move |index: usize| (chosen >> index & 1 == 1) == wanted;
            let kept = all.iter().enumerate().filter(move |(index, _)| bit(*index));
            kept.map(|(_, operation)| operation)
        };
        let partly = apply(&old, picked(true)).unwrap();
        // What is left to change is what was not chosen.
        assert_eq!(changes(&partly, &new).len(), picked(false).count());
    }
}

#[test]
fn a_patched_value_equals_the_same_value_parsed() {
    let old = value(r#"{"b":1,"a":[1]}"#);
    let new = value(r#"{"b":1,"a":[1,{"z":2,"5":3}],"7":0}"#);
    let patched = apply(&old, &changes(&old, &new)).unwrap();
    assert_eq!(patched, new);
    let expected = "{\n  \"7\": 0,\n  \"b\": 1,\n  \"a\": [\n    1,\n    {\n      \"5\": 3,\n      \"z\": 2\n    }\n  ]\n}";
    assert_eq!(text(&patched), expected);
}

#[test]
fn hand_made_changes_never_give_something_that_is_not_json() {
    let one = || value("1");
    let set = |path: Vec<PathSegment>| DiffOperation {
        path,
        change: Change::Modified {
            old: one(),
            new: one(),
        },
    };
    let array = value(r#"{"a":[0],"s":"text"}"#);
    let refused = |document: &Value, operation| {
        let result = apply(document, [&operation]);
        assert!(matches!(result, Err(CoreError::InvalidPatch(_))));
    };
    refused(&array, set(vec![key("a"), PathSegment::Index(2)]));
    refused(&array, set(vec![key("a"), key("name")]));
    refused(&value("5"), set(vec![key("a")]));
    refused(
        &array,
        DiffOperation {
            path: Vec::new(),
            change: Change::Removed { old: one() },
        },
    );
    // These do nothing, or create what is missing, as in the reference.
    let applied = |operation| text(&apply(&array, [&operation]).unwrap()).replace(['\n', ' '], "");
    assert_eq!(
        applied(set(vec![key("s"), key("x")])),
        r#"{"a":[0],"s":"text"}"#
    );
    assert_eq!(
        applied(set(vec![key("n"), PathSegment::Index(0), key("0")])),
        r#"{"a":[0],"s":"text","n":[{"0":1}]}"#
    );
    let mut far = set(vec![key("a"), PathSegment::Index(usize::MAX)]);
    far.change = Change::Added {
        value: one(),
        anchor: None,
    };
    assert_eq!(applied(far), r#"{"a":[0,1],"s":"text"}"#);
    // A removal also creates its way, and a null on it counts as missing.
    let nothing = value(r#"{"n":null}"#);
    for name in ["n", "m"] {
        let mut remove = set(vec![key(name), key("x")]);
        remove.change = Change::Removed { old: one() };
        let result = apply(&nothing, [&remove]).unwrap();
        let expected = format!("\"{name}\": {{}}");
        assert!(text(&result).contains(&expected), "{}", text(&result));
    }
}

#[test]
fn a_property_removed_and_set_again_goes_last() {
    let old = value(r#"{"a":1,"b":2}"#);
    let change = |change| DiffOperation {
        path: vec![key("a")],
        change,
    };
    let remove = change(Change::Removed { old: value("1") });
    let add = change(Change::Added {
        value: value("3"),
        anchor: None,
    });
    let result = apply(&old, [&remove, &add]).unwrap();
    assert_eq!(result, value(r#"{"b":2,"a":3}"#));
}

#[test]
fn a_change_below_a_replaced_value_lands_in_the_new_one() {
    let modify = |path: &[&str], new: &str| DiffOperation {
        path: path.iter().map(|name| key(name)).collect(),
        change: Change::Modified {
            old: value("0"),
            new: value(new),
        },
    };
    let old = value(r#"{"a":{"b":{"c":1}}}"#);
    let list = [
        modify(&["a", "b", "c"], "2"),
        modify(&["a"], r#"{"b":{}}"#),
        modify(&["a", "b"], r#"{"d":3}"#),
        modify(&["a", "b", "c"], "4"),
    ];
    let result = apply(&old, &list).unwrap();
    assert_eq!(result, value(r#"{"a":{"b":{"d":3,"c":4}}}"#));
}

#[test]
fn applying_drops_the_sign_of_zero_outside_the_changes() {
    let kinds = |value: &Value| -> Vec<bool> {
        let negative = |kind: &NodeKind| matches!(kind, NodeKind::Scalar(Scalar::Number(n)) if n.is_sign_negative());
        value
            .root()
            .children()
            .map(|(_, child)| negative(child.kind()))
            .collect()
    };
    let (old, new) = (value("[-0,1]"), value("[-0,-0]"));
    let result = apply(&old, &changes(&old, &new)).unwrap();
    assert_eq!(kinds(&result), [false, true]);
}

#[test]
fn records_are_matched_by_the_first_name_that_identifies_them() {
    let paths = |old: &str, new: &str| -> Vec<String> {
        let changes = changes(&value(old), &value(new));
        let path = |change: &DiffOperation| {
            let segments: Vec<_> = change.path.iter().map(PathSegment::to_js_string).collect();
            format_path(&segments).to_utf8().unwrap()
        };
        changes.iter().map(path).collect()
    };
    // By `id` the records moved; by `_id` they were edited in place.
    let old = r#"[{"_id":1,"id":1},{"_id":2,"id":2}]"#;
    let new = r#"[{"_id":1,"id":2},{"_id":2,"id":1}]"#;
    assert_eq!(paths(old, new), ["$[0]._id", "$[1]._id"]);
    // A null identifies nothing, so these are matched by content.
    let old = r#"[{"id":null,"v":1},{"id":1,"v":2}]"#;
    let new = r#"[{"id":1,"v":2},{"id":null,"v":1}]"#;
    assert_eq!(paths(old, new), ["$[0]", "$[1]"]);
}

#[test]
fn changes_share_the_names_on_their_way() {
    let long = "n".repeat(1_000_000);
    let list = |item: &str| format!("{{\"{long}\":[{}]}}", vec![item; 20_000].join(","));
    let (old, new) = (value(&list("1")), value(&list("2")));
    let start = Instant::now();
    let all = changes(&old, &new);
    let name = |change: &DiffOperation| match &change.path[0] {
        PathSegment::Key(name) => Arc::clone(name),
        PathSegment::Index(_) => panic!("not a name"),
    };
    // Copying the name for each change would take 40 GB.
    assert_eq!(all.len(), 20_000);
    assert!(all
        .iter()
        .all(|change| Arc::ptr_eq(&name(change), &name(&all[0]))));
    assert_eq!(apply(&old, &all).unwrap(), new);
    assert!(start.elapsed() < Duration::from_secs(20));
}

#[test]
fn paths_are_limited_together() {
    let (old, new) = (value("[[1,2],[3]]"), value("[[4,5],[6]]"));
    let mut options = DiffOptions {
        max_path_segments: 6,
        ..DiffOptions::default()
    };
    assert_eq!(compare(&old, &new, &options).unwrap().len(), 3);
    options.max_path_segments = 5;
    let Err(CoreError::Limit(limit)) = compare(&old, &new, &options) else {
        panic!("not limited");
    };
    assert_eq!((limit.resource, limit.requested), (Resource::Work, Some(6)));
}

#[test]
fn deep_and_wide_documents_stay_linear() {
    let start = Instant::now();
    let nested = |inner: &str| "[".repeat(50_000) + inner + &"]".repeat(50_000);
    let (old, new) = (value(&nested("1")), value(&nested("2")));
    let deep = changes(&old, &new);
    assert_eq!(deep[0].path.len(), 50_000);
    assert_eq!(apply(&old, &deep).unwrap(), new);

    let wide = |shift: usize| {
        let property = |i: usize| format!("\"k{i}\":{}", i + shift);
        format!(
            "{{{}}}",
            (0..50_000).map(property).collect::<Vec<_>>().join(",")
        )
    };
    let (old, new) = (value(&wide(0)), value(&wide(1)));
    let all = changes(&old, &new);
    assert_eq!(all.len(), 50_000);
    assert_eq!(apply(&old, &all).unwrap(), new);

    let records = |shift: usize| {
        let record = |i: usize| format!("{{\"id\":{},\"v\":{shift}}}", i + shift);
        format!(
            "[{}]",
            (0..20_000).map(record).collect::<Vec<_>>().join(",")
        )
    };
    let (old, new) = (value(&records(0)), value(&records(5)));
    let all = changes(&old, &new);
    assert_eq!(all.len(), 19_995 + 5 + 5);
    assert_eq!(apply(&old, &all).unwrap(), new);

    let missing = DiffOperation {
        path: vec![0.into(); 200_000],
        change: Change::Added {
            value: value("1"),
            anchor: None,
        },
    };
    let made = apply(&value("[]"), [&missing]).unwrap();
    assert_eq!(made.node_count(), 200_001);
    // Anything quadratic here takes minutes.
    assert!(start.elapsed() < Duration::from_secs(30));
}
