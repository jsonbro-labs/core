//! Contracts the pinned reference cannot supply: approved deviations, limits,
//! source spans, byte decoding, compact output and line-delimited records.

use jsonbro_core::{
    format, minify, parse, parse_bytes, parse_records, parse_records_bytes, parse_string,
    parse_utf16, project_value, CoordinateSpace, CoreError, Document, FormatOptions, JsString,
    Limits, NodeId, NodeKind, NodeRef, ParseOptions, RepairKind, Resource, Scalar, Utf8Policy,
    ValueRef,
};

fn doc(text: &str) -> Document {
    parse(text, &ParseOptions::default()).unwrap()
}
fn compact(document: &Document) -> String {
    minify(document, usize::MAX).unwrap().to_utf8().unwrap()
}
fn pretty(document: &Document) -> String {
    let formatted = format(document, &FormatOptions::default()).unwrap();
    formatted.text().to_utf8().unwrap()
}
fn kinds(document: &Document) -> Vec<RepairKind> {
    document.repairs().iter().map(|r| r.kind).collect()
}
fn exceeded<T: std::fmt::Debug>(result: Result<T, CoreError>) -> Resource {
    match result {
        Err(CoreError::Limit(limit)) => limit.resource,
        other => panic!("expected a limit, got {other:?}"),
    }
}
fn limited(change: impl FnOnce(&mut Limits)) -> ParseOptions {
    let mut options = ParseOptions::default();
    change(&mut options.limits);
    options
}

#[test]
fn proto_is_an_ordinary_own_key() {
    let document = doc(r#"{"__proto__":{"marker":42},"constructor":2}"#);
    let value = project_value(&document).unwrap();
    let entries: Vec<(String, ValueRef<'_>)> = value
        .root()
        .children()
        .map(|(key, child)| (key.unwrap().to_utf8().unwrap(), child))
        .collect();
    assert_eq!(entries[0].0, "__proto__");
    assert_eq!(entries[1].0, "constructor");
    let (key, marker) = entries[0].1.children().next().unwrap();
    assert_eq!(key, Some(&JsString::from("marker")));
    assert_eq!(marker.kind(), &NodeKind::Scalar(Scalar::Number(42.0)));
}

#[test]
fn text_keeps_duplicates_that_the_value_resolves() {
    let document = doc(r#"{"b":1,"2":0,"b":[2]}"#);
    assert_eq!(compact(&document), r#"{"b":1,"2":0,"b":[2]}"#);
    let value = project_value(&document).unwrap();
    let keys: Vec<_> = value
        .root()
        .children()
        .map(|(key, _)| key.unwrap())
        .collect();
    assert_eq!(keys, [&JsString::from("2"), &JsString::from("b")]);
    // root, 0, [2] and 2: the overwritten 1 is not projected.
    assert_eq!(value.node_count(), 4);
}

#[test]
fn compact_output_drops_only_optional_whitespace() {
    let document = doc("{ 'a b' : [ 1.0 , { } , [ ] ] , c: \"x  y\" }");
    assert_eq!(compact(&document), r#"{"a b":[1,{},[]],"c":"x  y"}"#);
    assert_eq!(
        pretty(&document),
        "{\n  \"a b\": [\n    1,\n    {},\n    []\n  ],\n  \"c\": \"x  y\"\n}"
    );
    let reparsed = doc(&compact(&document));
    assert!(reparsed.repairs().is_empty());
    assert_eq!(pretty(&reparsed), pretty(&document));
}

#[test]
fn spans_cover_what_each_node_was_read_from() {
    let text = r#"{"😀": [1, "é"], "open": {"#;
    let document = doc(text);
    let units: Vec<u16> = text.encode_utf16().collect();
    let slice = |node: NodeRef<'_>| {
        let span = node.span().unwrap();
        assert_eq!(span.space, CoordinateSpace::Original);
        String::from_utf16(&units[span.start..span.end]).unwrap()
    };
    let root = document.node(document.root().unwrap()).unwrap();
    let array = document.node(root.first_child().unwrap()).unwrap();
    let one = document.node(array.first_child().unwrap()).unwrap();
    let last = document.node(array.next_sibling().unwrap()).unwrap();
    assert_eq!(slice(root), text);
    assert_eq!(slice(array), r#"[1, "é"]"#);
    assert_eq!(slice(one), "1");
    assert_eq!(slice(last), "{");
    // A value invented by a repair was not read from anywhere.
    let invented = doc(r#"{"a":}"#);
    let root = invented.node(invented.root().unwrap()).unwrap();
    let null = invented.node(root.first_child().unwrap()).unwrap();
    assert_eq!(null.span(), None);
}

#[test]
fn escaped_documents_report_prepared_coordinates() {
    let document = doc(r#"{\"id\":112}"#);
    assert_eq!(kinds(&document), [RepairKind::EscapedQuotes]);
    assert_eq!(document.coordinate_space(), CoordinateSpace::Prepared);
    assert_eq!(document.coordinate_text(), &JsString::from(r#"{"id":112}"#));
    assert_eq!(document.source(), &JsString::from(r#"{\"id\":112}"#));
    assert_eq!(compact(&document), r#"{"id":112}"#);
}

#[test]
fn bytes_follow_the_requested_policy() {
    let options = ParseOptions::default();
    let bytes = b"\xef\xbb\xbf[\"\xff\"]";
    assert_eq!(
        parse_bytes(bytes, Utf8Policy::Strict, &options).unwrap_err(),
        CoreError::InvalidUtf8 { offset: 5 }
    );
    let replaced = parse_bytes(bytes, Utf8Policy::Replace, &options).unwrap();
    assert_eq!(compact(&replaced), "[\"\u{fffd}\"]");
    let marked = parse_bytes(b"\xef\xbb\xbf1", Utf8Policy::Strict, &options).unwrap();
    assert!(marked.repairs().is_empty());
}

#[test]
fn every_limit_is_exact_and_typed() {
    let nodes = limited(|l| l.max_nodes = 3);
    assert!(parse("[1,2]", &nodes).is_ok());
    assert_eq!(exceeded(parse("[1,2,3]", &nodes)), Resource::Nodes);

    let depth = limited(|l| l.max_depth = 2);
    assert!(parse("[[]]", &depth).is_ok());
    assert_eq!(exceeded(parse("[[[]]]", &depth)), Resource::Depth);

    let repairs = limited(|l| l.max_repairs = 1);
    assert!(parse("['a']", &repairs).is_ok());
    assert_eq!(exceeded(parse("['a','b']", &repairs)), Resource::Repairs);
    // The note about decoding counts too.
    let none = limited(|l| l.max_repairs = 0);
    assert_eq!(exceeded(parse(r#"{\"a\":1}"#, &none)), Resource::Repairs);

    // Three-byte characters: the unit count decides, not the byte count.
    let input = limited(|l| l.max_input_units = 4);
    assert!(parse("\"€€\"", &input).is_ok());
    assert!(parse_bytes("\u{feff}\"€€\"".as_bytes(), Utf8Policy::Strict, &input).is_ok());
    assert_eq!(exceeded(parse("\"€€€\"", &input)), Resource::Input);
    assert_eq!(exceeded(parse_utf16(&[32; 5], &input)), Resource::Input);
    assert_eq!(exceeded(parse_records("1\n2\n3", &input)), Resource::Input);

    let document = doc("[1]");
    assert_eq!(minify(&document, 3).unwrap().len(), 3);
    assert_eq!(exceeded(minify(&document, 2)), Resource::Output);
    let huge = FormatOptions {
        indent: usize::MAX,
        ..FormatOptions::default()
    };
    assert_eq!(exceeded(format(&document, &huge)), Resource::Output);
}

#[test]
fn default_limits_accept_a_large_document_that_needs_repair_throughout() {
    // One repair per string: a few megabytes of Python output has this many.
    let text = format!("[{}]", vec!["'x'"; 150_000].join(","));
    let document = doc(&text);
    assert_eq!(document.repairs().len(), 150_000);
    assert_eq!(document.node_count(), 150_001);
}

#[test]
fn default_limits_accept_as_many_nodes_as_an_ordinary_25_mb_file_has() {
    let count = 2_500_000;
    assert_eq!(
        doc(&format!("[0{}]", ",0".repeat(count))).node_count(),
        count + 2
    );
}

#[test]
fn deep_documents_are_processed_and_dropped_without_recursion() {
    let depth = Limits::default().max_depth;
    let document = doc(&"[".repeat(depth));
    assert_eq!(document.node_count(), depth);
    assert_eq!(compact(&document).len(), depth * 2);
    assert_eq!(project_value(&document).unwrap().node_count(), depth);
}

#[test]
fn records_share_limits_and_bytes_lose_their_mark() {
    let nodes = limited(|l| l.max_nodes = 3);
    assert_eq!(parse_records("1\n[2]", &nodes).unwrap().len(), 2);
    assert_eq!(
        exceeded(parse_records("1\n[2]\n3", &nodes)),
        Resource::Nodes
    );
    let repairs = limited(|l| l.max_repairs = 1);
    assert!(parse_records("'a'\n1", &repairs).is_ok());
    let error = exceeded(parse_records("'a'\n'b'", &repairs));
    assert_eq!(error, Resource::Repairs);

    let bytes = "\u{feff}{\"a\":1}\n2".as_bytes();
    let options = ParseOptions::default();
    let records = parse_records_bytes(bytes, Utf8Policy::Strict, &options).unwrap();
    assert_eq!((records.len(), records[1].offset), (2, 8));
    assert!(records[0].document.repairs().is_empty());

    // A string that is never closed would show a line end that is still there.
    let records = parse_records("\"abc\r\n1", &options).unwrap();
    assert_eq!(compact(&records[0].document), "\"abc\"");
    assert_eq!(records[0].document.source().to_utf8().unwrap(), "\"abc");
}

#[test]
fn input_errors_report_the_real_size() {
    let options = limited(|l| l.max_input_units = 2);
    let text = "\"€€\"";
    let errors = [
        parse(text, &options).unwrap_err(),
        parse_bytes(text.as_bytes(), Utf8Policy::Strict, &options).unwrap_err(),
        parse_records(text, &options).unwrap_err(),
    ];
    for error in errors {
        let CoreError::Limit(limit) = error else {
            panic!("expected a limit, got {error:?}");
        };
        assert_eq!(limit.requested, Some(4));
    }
}

#[test]
fn records_isolate_faults_and_locate_themselves() {
    let text = "{\"a\":1}\r\n\n  \t\r\n{b:\n\"é\"";
    let records = parse_records(text, &ParseOptions::default()).unwrap();
    let units: Vec<u16> = text.encode_utf16().collect();
    let summary: Vec<_> = records
        .iter()
        .map(|r| (r.line, r.offset, compact(&r.document)))
        .collect();
    assert_eq!(
        summary,
        [
            (1, 0, r#"{"a":1}"#.to_owned()),
            (4, 15, r#"{"b":null}"#.to_owned()),
            (5, 19, "\"é\"".to_owned()),
        ]
    );
    for record in &records {
        let source = record.document.source().units();
        assert_eq!(&units[record.offset..record.offset + source.len()], source);
    }
    assert!(records[0].document.repairs().is_empty());
    assert!(!records[1].document.repairs().is_empty());
    assert!(records[2].document.repairs().is_empty());
    assert!(parse_records("", &ParseOptions::default())
        .unwrap()
        .is_empty());
}

/// Links between nodes, whichever way the document was made and however its storage is
/// divided. 3,000 records make about 24,000 nodes.
#[test]
fn nodes_are_linked_consistently_in_large_documents() {
    fn check(document: &Document) {
        let node = |id: NodeId| document.node(id).unwrap();
        let mut linked = 1;
        for index in 0..document.node_count() {
            let container = node(NodeId::from_index(index));
            let mut next = container.first_child();
            let mut children = 0;
            while let Some(id) = next {
                assert_eq!(node(id).parent(), Some(container.id()));
                let named = matches!(container.kind(), NodeKind::Object);
                assert_eq!(node(id).key().is_some(), named);
                next = node(id).next_sibling();
                children += 1;
            }
            assert_eq!(children, container.child_count());
            linked += children;
        }
        assert_eq!(linked, document.node_count());
    }
    let records: Vec<_> = (0..3000)
        .map(|n| format!(r#"{{"id":{n},"tags":["a",{{}},[]],"k{n}":{{"id":"x"}}}}"#))
        .collect();
    let text = format!("[{}]", records.join(","));
    let options = ParseOptions::default();
    let parsed = parse(&text, &options).unwrap();
    check(&parsed);
    assert_eq!(
        minify(&parsed, usize::MAX).unwrap().to_utf8().unwrap(),
        text
    );

    let built = project_value(&parsed).unwrap().to_document().unwrap();
    check(&built);
    assert_eq!(built.node_count(), parsed.node_count());
    assert_eq!(minify(&built, usize::MAX).unwrap().to_utf8().unwrap(), text);

    let missing = NodeId::from_index(parsed.node_count());
    assert!(parsed.node(missing).is_err());
    assert!(parsed.node(NodeId::from_index(usize::MAX)).is_err());
}

#[test]
fn a_string_given_away_is_parsed_without_a_copy() {
    let input = JsString::from(r#"{"a": [1, "b"]}"#);
    let at = input.units().as_ptr();
    let copied = parse_utf16(input.units(), &ParseOptions::default()).unwrap();
    let document = parse_string(input, &ParseOptions::default()).unwrap();
    assert_eq!(document.source().units().as_ptr(), at);
    assert_eq!(document.source(), copied.source());
    let text = |document| minify(document, 100).unwrap();
    assert_eq!(text(&document), text(&copied));
    let formatted = format(&document, &FormatOptions::default()).unwrap();
    assert_eq!(formatted.text().clone(), formatted.into_text());
}

/// Duplicates count within one object, whatever nested or neighbouring objects are called.
#[test]
fn duplicate_names_are_found_around_nested_objects() {
    let duplicates = |text: &str| {
        let document = doc(text);
        let repairs = document.repairs().iter();
        let found = repairs.filter(|repair| repair.kind == RepairKind::DuplicateKey);
        found.map(|repair| repair.offset).collect::<Vec<_>>()
    };
    assert_eq!(
        duplicates(r#"{"a":{"a":{"a":1}},"b":[{"a":1},{"a":2}]}"#),
        []
    );
    assert_eq!(duplicates(r#"{"a":1,"b":{"a":2},"a":3}"#), [19]);
    assert_eq!(
        duplicates(r#"{"a":1,"b":{"c":{"a":2,"a":3}},"d":{"a":4},"a":5}"#),
        [23, 43]
    );
    // The same with more names than are compared one by one.
    let many = |last: &str| {
        let names: String = (0..40).map(|n| format!(r#""n{n}":{{"n0":0}},"#)).collect();
        format!(r#"{{{names}"{last}":1}}"#)
    };
    assert_eq!(duplicates(&many("n40")), []);
    let text = many("n0");
    assert_eq!(duplicates(&text), [text.len() - 7]);
    // A container left open or closed by the wrong bracket still gives its names back.
    assert_eq!(duplicates(r#"{"a":1,"b":{"a":2],"a":3}"#), [19]);
}
