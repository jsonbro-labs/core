//! E-004, approved: a number keeps its digits wherever binary64 would change its value.
//! The reference rounds it, or replaces it by null.

use jsonbro_core::{
    apply, compare, format, minify, parse, parse_records, project_value, Change, DiffOperation,
    DiffOptions, Document, FormatOptions, NodeKind, NodeType, ParseOptions, RepairKind, Scalar,
    SearchOptions, Value,
};

const ID: &str = "12345678901234567890";

fn doc(text: &str) -> Document {
    parse(text, &ParseOptions::default()).unwrap()
}
fn compact(document: &Document) -> String {
    minify(document, usize::MAX).unwrap().to_utf8().unwrap()
}
fn repairs(document: &Document) -> Vec<(RepairKind, String)> {
    let repairs = document.repairs().iter();
    repairs
        .map(|repair| (repair.kind, repair.message.to_utf8().unwrap()))
        .collect()
}
fn value(text: &str) -> Value {
    project_value(&doc(text)).unwrap()
}
fn changes(old: &str, new: &str) -> Vec<DiffOperation> {
    compare(&value(old), &value(new), &DiffOptions::default()).unwrap()
}
fn text(value: &Value) -> String {
    compact(&value.to_document().unwrap())
}

#[test]
fn the_goldens_that_round_or_drop_numbers_are_replaced() {
    // parse/overflow and candidates/a/a-nonfinite: only the words are still null.
    let document = doc("1e400");
    assert_eq!(compact(&document), "1e400");
    assert!(document.repairs().is_empty());
    let document = doc("[1e400,NaN,Infinity,-Infinity]");
    assert_eq!(compact(&document), "[1e400,null,null,null,null]");
    assert_eq!(document.repairs().len(), 5);
    // parse/large-integer.
    assert_eq!(compact(&doc("9007199254740993")), "9007199254740993");
    // candidates/c/c-overflow-tokenizer and candidates/c/c-rounded-integer: no change there.
    for (from, to) in [("1e400", "null"), ("9007199254740992", "9007199254740993")] {
        let found = changes(from, to);
        let [change] = &found[..] else {
            panic!("{found:?}");
        };
        assert!(change.path.is_empty());
        let Change::Modified { old, new } = &change.change else {
            panic!("{change:?}");
        };
        assert_eq!((text(old), text(new)), (from.into(), to.into()));
    }
}

#[test]
fn documents_keep_long_numbers_and_reduce_the_others() {
    let document =
        doc("[12345678901234567890, 3.14159265358979323846, 1E400, 1e-400, 1.0, 1e2, -0]");
    assert_eq!(
        compact(&document),
        "[12345678901234567890,3.14159265358979323846,1E400,1e-400,1,100,0]"
    );
    assert!(document.repairs().is_empty());
    assert_eq!(compact(&doc(&compact(&document))), compact(&document));

    let formatted = format(&document, &FormatOptions::default()).unwrap();
    let node = formatted.tree_node(1).unwrap();
    assert_eq!(node.node_type, NodeType::Number);
    assert_eq!(formatted.value_text(1).unwrap().to_utf8().unwrap(), ID);
    let found = formatted.search(&"567890".into(), &SearchOptions::default());
    assert_eq!(found.unwrap().matches.len(), 2);

    let records = parse_records(&format!("{ID}\n{{\"id\":{ID}}}"), &ParseOptions::default());
    let last = records.unwrap().pop().unwrap();
    assert!(compact(&last.document).contains(ID));
}

#[test]
fn a_long_number_that_is_not_json_is_corrected_only_in_form() {
    let document = doc("[+12345678901234567890, -.12345678901234567891, 0012345678901234567890]");
    assert_eq!(
        compact(&document),
        "[12345678901234567890,-0.12345678901234567891,12345678901234567890]"
    );
    let rewritten = |from: &str, to: &str| {
        let message = format!("Number \"{from}\" rewritten as {to}.");
        (RepairKind::NumberFormat, message)
    };
    assert_eq!(
        repairs(&document),
        [
            rewritten("+12345678901234567890", ID),
            rewritten("-.12345678901234567891", "-0.12345678901234567891"),
        ]
    );
}

#[test]
fn property_names_keep_long_numbers_too() {
    let document = doc("{12345678901234567890: 1, 12345678901234567891: 2, 1e400: 3}");
    assert_eq!(
        compact(&document),
        r#"{"12345678901234567890":1,"12345678901234567891":2,"1e400":3}"#
    );
    let mut kinds = repairs(&document).into_iter().map(|(kind, _)| kind);
    assert!(kinds.all(|kind| kind == RepairKind::UnquotedKey));
}

#[test]
fn comparing_goes_by_value_and_applying_keeps_every_digit() {
    for (old, new) in [("1.0", "1"), ("1e400", "10e399"), ("[-0]", "[0]")] {
        assert!(changes(old, new).is_empty(), "{old} and {new}");
    }
    for (old, new) in [
        (ID, "12345678901234567891"),
        ("9007199254740993", "9007199254740992"),
        ("1e400", "-1e400"),
        ("1e-400", "0"),
        (ID, "\"12345678901234567890\""),
    ] {
        assert_eq!(changes(old, new).len(), 1, "{old} and {new}");
    }

    let old = r#"{"a":[{"id":12345678901234567890,"n":1}],"b":1e400}"#;
    let new =
        r#"{"a":[{"id":12345678901234567891,"n":1},{"id":12345678901234567890,"n":2}],"b":1e400}"#;
    let found = changes(old, new);
    // The records are told apart by identifiers that binary64 cannot tell apart.
    assert_eq!(found.len(), 2);
    assert_eq!(text(&apply(&value(old), &[]).unwrap()), old);
    let applied = text(&apply(&value(old), &found).unwrap());
    assert!(
        applied.contains(r#"{"id":12345678901234567890,"n":2}"#),
        "{applied}"
    );
    assert!(
        applied.contains(r#"{"id":12345678901234567891,"n":1}"#),
        "{applied}"
    );
}

#[test]
fn scalars_survive_serialisation() {
    let kind = value(ID).root().kind().clone();
    let NodeKind::Scalar(scalar @ Scalar::LongNumber(_)) = kind else {
        panic!("{kind:?}");
    };
    let json = serde_json::to_string(&scalar).unwrap();
    assert_eq!(serde_json::from_str::<Scalar>(&json).unwrap(), scalar);
    // What binary64 can hold is never a long number, so each value has one representation.
    assert!(serde_json::from_str::<Scalar>(r#"{"LongNumber":"1"}"#).is_err());
}
