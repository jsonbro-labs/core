//! Tree contracts beyond the pinned goldens: refusals, limits, source links,
//! independent fold states and cost.

use jsonbro_core::{
    format, format_path, parse, ClosingLines, CoreError, Folds, FormatOptions, FormattedDocument,
    JsString, LineKind, LineRow, NodeType, ParseOptions,
};

fn formatted(text: &str) -> FormattedDocument {
    let document = parse(text, &ParseOptions::default()).unwrap();
    format(&document, &FormatOptions::default()).unwrap()
}
fn path(segments: &[&str]) -> Vec<JsString> {
    segments.iter().map(|&s| JsString::from(s)).collect()
}

#[test]
fn lines_link_back_to_the_source_that_produced_them() {
    let source = "{ 'a' : [ 1 , { } ] ,\n b : tru }";
    let document = parse(source, &ParseOptions::default()).unwrap();
    let text = format(&document, &FormatOptions::default()).unwrap();
    let written = |line: usize| {
        let node = document.node(text.line(line).unwrap().node).unwrap();
        let span = node.span().unwrap();
        // The source is ASCII, so units are bytes.
        &source[span.start..span.end]
    };
    let lines: Vec<_> = (0..text.line_count()).map(written).collect();
    let array = "[ 1 , { } ]";
    assert_eq!(lines, [source, array, "1", "{ }", array, "tru", source]);
}

#[test]
fn closers_and_missing_lines_are_refused_as_nodes() {
    let text = formatted("{\"a\":[1]}");
    let closer = text.line(3).unwrap();
    assert_eq!((closer.kind, closer.parent), (LineKind::Closer, Some(1)));
    for line in [3, 4, 5, usize::MAX] {
        let refused = CoreError::InvalidLine(line);
        assert_eq!(text.tree_node(line).unwrap_err(), refused);
        assert_eq!(text.path_for_line(line).unwrap_err(), refused);
        assert_eq!(text.subtree_text(line).unwrap_err(), refused);
        assert_eq!(text.value_text(line).unwrap_err(), refused);
    }
    assert_eq!(text.line_text(4).unwrap(), [125]);
    assert_eq!(text.line(5).unwrap_err(), CoreError::InvalidLine(5));
    assert!(text.line_text(5).is_err());

    let mut folds = Folds::new(&text, ClosingLines::Show).unwrap();
    folds.toggle(usize::MAX).unwrap();
    assert!(!folds.expose(usize::MAX).unwrap());
    assert!(!folds.is_collapsed(usize::MAX));
    assert_eq!(folds.fold_hiding(usize::MAX), None);
    assert_eq!((folds.row_at(5), folds.line_at(5)), (None, None));
    assert_eq!(folds.lines_at(3..usize::MAX).collect::<Vec<_>>(), [3, 4]);
    assert_eq!(folds.lines_at(usize::MAX..usize::MAX).count(), 0);
}

#[test]
fn spans_tile_the_text_and_parents_enclose_their_lines() {
    for source in [
        "{\"a\":{\"b\":[[1],2]},\"c\":{}}",
        "[1],[[2]],{\"k\":[]}",
        "7",
    ] {
        let text = formatted(source);
        let mut next = 0;
        for number in 0..text.line_count() {
            let line = text.line(number).unwrap();
            assert_eq!(line.span.start, next);
            next = line.span.end + 1;
            if let Some(parent) = line.parent {
                let enclosing = text.line(parent).unwrap();
                assert!(parent < number && number <= enclosing.fold_end.unwrap());
                let deeper = usize::from(line.kind != LineKind::Closer);
                assert_eq!(line.depth, enclosing.depth + deeper);
            }
        }
        assert_eq!(next, text.text().len() + 1);
    }
}

#[test]
fn a_hit_on_a_closing_bracket_leads_to_its_container() {
    let text = formatted("{\"a\":{\"b\":[[1],2]}}");
    let hit = text.line(5).unwrap();
    assert_eq!(hit.kind, LineKind::Closer);
    let found = text.path_for_line(hit.parent.unwrap()).unwrap();
    assert_eq!(format_path(&found), JsString::from("$.a.b[0]"));
}

#[test]
fn views_of_one_document_fold_independently_and_outlive_it() {
    let text = formatted("{\"a\":{\"b\":[1,2]}}");
    let mut tree = Folds::new(&text, ClosingLines::Hide).unwrap();
    let source = Folds::new(&text, ClosingLines::Show).unwrap();
    drop(text);
    tree.toggle(1).unwrap();
    assert_eq!((tree.visible_count(), source.visible_count()), (2, 8));
    // A fold inside a closed one is remembered.
    tree.toggle(2).unwrap();
    assert_eq!(tree.fold_hiding(3), Some(2));
    tree.toggle(1).unwrap();
    assert_eq!(tree.lines_at(0..9).collect::<Vec<_>>(), [0, 1, 2]);
}

#[test]
fn a_name_past_the_reference_cutoff_reads_as_unnamed() {
    // Two quotes and 65,533 units are the longest spelling that is recorded.
    for (length, named) in [(65_533, true), (65_534, false)] {
        let name = "k".repeat(length);
        let text = formatted(&format!("{{\"{name}\":true,\"{name}\":[1]}}"));
        let scalar = text.tree_node(1).unwrap();
        assert_eq!(scalar.key.is_some(), named);
        assert_eq!(scalar.index, (!named).then_some(0));
        let expected = if named {
            NodeType::Boolean
        } else {
            NodeType::String
        };
        assert_eq!(scalar.node_type, expected);
        let found = text.line_for_path(&path(&[&name])).unwrap();
        assert_eq!(found, named.then_some(1));
        // Copying a container's value never includes its name.
        let value = text.value_text(2).unwrap();
        assert_eq!(value, JsString::from("[\n  1\n]"));
    }
}

#[test]
fn paths_are_spelled_for_display() {
    let spelled = |segments: &[&str]| format_path(&path(segments)).to_utf8().unwrap();
    assert_eq!(spelled(&[]), "$");
    assert_eq!(spelled(&["users", "3", "email"]), "$.users[3].email");
    assert_eq!(
        spelled(&["", "a b", "\"", "é", "_x$1", "1a"]),
        r#"$[""]["a b"]["\""]["é"]._x$1["1a"]"#
    );
}

#[test]
fn deep_and_wide_documents_do_not_rescan_from_the_start() {
    let count = 200_000;
    let text = formatted(&format!("[{}]", vec!["{\"a\":0}"; count].join(",")));
    // Reading every path back by scanning earlier siblings would be 10^10 steps.
    for item in 0..count {
        let expected = [item.to_string().into(), JsString::from("a")];
        assert_eq!(text.path_for_line(3 * item + 2).unwrap(), expected);
    }
    let depth = 5_000;
    let text = formatted(&"[".repeat(depth));
    assert_eq!(text.path_for_line(depth - 1).unwrap().len(), depth - 1);
    let mut folds = Folds::new(&text, ClosingLines::Hide).unwrap();
    folds.collapse_all().unwrap();
    assert!(folds.expose(depth - 1).unwrap());
    assert_eq!(folds.row_at(depth - 1), Some(depth - 1));
}

/// Everything a view asks of a document, for whatever answers it gives.
fn read_all(document: &FormattedDocument) {
    for closers in [ClosingLines::Show, ClosingLines::Hide] {
        let mut folds = Folds::new(document, closers).unwrap();
        for line in 0..document.line_count() {
            folds.toggle(line).unwrap();
            folds.graph(50).unwrap();
            folds.expose(line).unwrap();
            let _ = (
                folds.row_at(line),
                folds.line_at(line),
                folds.fold_hiding(line),
            );
        }
        folds.collapse_all().unwrap();
    }
    for line in 0..document.line_count() {
        document.line(line).unwrap();
        document.line_text(line).unwrap();
        if let Ok(path) = document.path_for_line(line) {
            document.line_for_path(&path).unwrap();
        }
        let _ = document.tree_node(line);
        let _ = document.subtree_text(line);
        let _ = document.value_text(line);
    }
    document.depth_that_fits(3).unwrap();
}

#[test]
fn rows_rebuild_a_document_and_bad_ones_are_refused() {
    let long = format!(r#"{{"{}": [1, {{}}]}}"#, "k".repeat(70_000));
    let nested = r#"{"a": [1, {"b": [], "c": [[2, "x\ny"]]}], "": null, "d": {"e": {"f": 1}}}"#;
    for source in ["", "7", "[]", "[1], {\"a\": [2]}", nested, long.as_str()] {
        let parsed = parse(source, &ParseOptions::default()).unwrap();
        let original = format(&parsed, &FormatOptions::default()).unwrap();
        let rows: Vec<_> = original.rows(0..usize::MAX).collect();
        let rebuild = |rows: &[LineRow]| {
            FormattedDocument::from_rows(original.text().clone(), rows.iter().copied())
        };
        assert_eq!(rebuild(&rows).unwrap(), original);

        // Whatever is still accepted after one number changed must be safe to read.
        let numbers = [0, 1, 2, 3, 4, 5, 9, 14, 40, u32::MAX - 1, u32::MAX];
        for line in 0..rows.len() {
            for column in 0..rows[line].len() {
                for number in numbers {
                    let mut changed = rows.clone();
                    changed[line][column] = number;
                    if let Ok(document) = rebuild(&changed) {
                        // Kind, name and node: the rest follows from the other lines.
                        let free = [2, 7, 8, 9].contains(&column);
                        assert!(free || changed == rows, "line {line}, number {column}");
                        read_all(&document);
                    }
                }
            }
            let mut fewer = rows.clone();
            fewer.remove(line);
            if let Ok(document) = rebuild(&fewer) {
                read_all(&document);
            }
        }
        // The rows of one text do not fit another.
        for text in ["", "{}", "[\n1\n]"] {
            if let Ok(document) = FormattedDocument::from_rows(text.into(), rows.iter().copied()) {
                read_all(&document);
            }
        }
    }
    // Folds that cross would show the same line many times over.
    let array = |start, depth, fold_end, count, ordinal| {
        [start, depth, 2, fold_end, count, ordinal, 0, 0, 0, 0]
    };
    let crossing = [
        array(0, 0, 4, 3, 0),
        array(2, 1, 3, 1, 0),
        array(4, 1, 4, 1, 1),
        array(6, 1, 0, 0, 2),
        [8, 0, 3, 0, 0, 0, 0, 0, 0, 0],
    ];
    assert_eq!(
        FormattedDocument::from_rows("[\n[\n[\n[\n]".into(), crossing),
        Err(CoreError::InvalidLine(2))
    );
    assert_eq!(
        FormattedDocument::from_rows("".into(), []),
        Err(CoreError::InvalidLine(0))
    );
}
