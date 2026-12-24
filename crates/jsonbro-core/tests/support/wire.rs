//! The oracle's wire format, for comparing Rust output with pinned TypeScript.
//!
//! Shared by the golden tests and the `oracle_wire` example. See
//! `tools/oracle/README.md` for the format itself.

use jsonbro_core::{
    apply, compare, format, format_number, format_path, parse_utf16, project_value, tokenize_utf16,
    Change, ClosingLines, CoreError, DiffOperation, DiffOptions, Folds, FormatOptions,
    FormattedDocument, Graph, JsString, Limits, LineKind, NodeKind, NodeType, ParseOptions,
    PathSegment, Repair, Scalar, SearchOptions, SearchScope, Value, ValueRef,
};
use serde::de::{Deserializer, Error, Visitor};
use serde::Deserialize;
use serde_json::{json, value::RawValue, Value as Json};

/// A processing request; unknown members are ignored.
#[derive(Deserialize)]
pub struct Request {
    #[serde(alias = "operation")]
    pub op: String,
    #[serde(default, deserialize_with = "utf16")]
    pub input: Vec<u16>,
    #[serde(default, alias = "config")]
    pub options: Options,
    #[serde(default)]
    pub queries: Queries,
    #[serde(default)]
    pub actions: Vec<Json>,
    #[serde(default)]
    paths: Vec<Vec<Units>>,
    #[serde(default)]
    toggle: Vec<usize>,
    #[serde(rename = "collapseDepth")]
    collapse_depth: Option<usize>,
    /// Two documents, each as a JSON value or as text to repair.
    #[serde(rename = "oldValue")]
    old_value: Option<Box<RawValue>>,
    #[serde(rename = "newValue")]
    new_value: Option<Box<RawValue>>,
    #[serde(rename = "oldInput")]
    old_input: Option<Units>,
    #[serde(rename = "newInput")]
    new_input: Option<Units>,
    #[serde(rename = "strictMode")]
    strict_mode: Option<bool>,
    /// Prefix for reported paths, always as property names.
    #[serde(default)]
    path: Vec<Units>,
    /// What to search for.
    term: Option<Units>,
    /// Which operations to apply, in this order; all of them by default.
    select: Option<Vec<usize>>,
    /// For `apply`: a document and changes written by hand.
    original: Option<Box<RawValue>>,
    #[serde(default)]
    diffs: Vec<HandMade>,
}
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub indent: Option<usize>,
    hide_closers: Option<bool>,
    budget: Option<usize>,
    #[serde(default)]
    budgets: Vec<usize>,
    align_budget: Option<usize>,
    strict_mode: Option<bool>,
    #[serde(default)]
    match_case: bool,
    #[serde(default)]
    regex: bool,
    #[serde(default)]
    scope: SearchScope,
    /// Only for Rust.
    max_work: Option<usize>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HandMade {
    #[serde(rename = "type")]
    kind: String,
    path: Vec<Units>,
    kinds: Option<Vec<String>>,
    #[serde(default)]
    array_anchor: Json,
    old_value: Option<Box<RawValue>>,
    new_value: Option<Box<RawValue>>,
}
/// What a `document-model`, `fold-model` or `graph-model` request asks to see.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Queries {
    all_line_metadata: bool,
    all_node_views: bool,
    all_subtrees: bool,
    semantic_value: bool,
    diagnostics: bool,
    depth_that_fits: bool,
    paths: Option<Vec<Vec<Units>>>,
    copy_paths: Option<Vec<Vec<Units>>>,
    node_lines: Option<Vec<i64>>,
    path_for_lines: Option<Vec<i64>>,
    subtree_lines: Option<Vec<i64>>,
    window: Option<Window>,
}
#[derive(Deserialize)]
struct Window {
    from: usize,
    to: usize,
}
/// A path segment.
#[derive(Deserialize)]
#[serde(transparent)]
struct Units(#[serde(deserialize_with = "utf16")] Vec<u16>);

/// Run a request, or return `None` for an operation Rust does not have yet.
pub fn execute(request: &Request) -> Option<Result<Json, CoreError>> {
    match request.op.as_str() {
        "tokenize" => Some(tokenize(&request.input)),
        "parse" => Some(parse(&request.input)),
        "format" => Some(pretty(&request.input, request.options.indent)),
        "tree" => Some(tree(request)),
        "document-model" => Some(document_model(request)),
        "fold-model" => Some(fold_model(request)),
        "copies" => Some(copies(request)),
        "graph" => Some(formatted(request).and_then(|document| {
            let budget = request.options.budget.unwrap_or(Graph::DEFAULT_BUDGET);
            graph(&folded(&document, request)?, budget)
        })),
        "graph-model" => Some(graph_model(request)),
        "search" => Some(search(request)),
        "line-tokens" => Some(line_tokens(request)),
        "diff" => Some(diff(request)),
        "patch" => Some(patch(request)),
        "patched-text" => Some(patched_text(request)),
        // Anchors that are negative or fractional cannot be expressed in Rust.
        "apply" if request.diffs.iter().all(|diff| anchor(diff).is_ok()) => {
            Some(hand_made(request))
        }
        _ => None,
    }
}

fn search(request: &Request) -> Result<Json, CoreError> {
    let term = JsString::from_units(request.term.as_ref().map_or(vec![], |term| term.0.clone()));
    let defaults = SearchOptions::default();
    let options = SearchOptions {
        match_case: request.options.match_case,
        regex: request.options.regex,
        scope: request.options.scope,
        max_work: request.options.max_work.unwrap_or(defaults.max_work),
        ..defaults
    };
    let result = match formatted(request)?.search(&term, &options) {
        Err(CoreError::InvalidPattern(reason)) => {
            // JavaScript's message, which has the pattern and its flags in it.
            let flags = if options.match_case { "g" } else { "gi" };
            let mut message = JsString::from("Invalid regular expression: /")
                .units()
                .to_vec();
            message.extend(term.units());
            message.extend(format!("/{flags}: {reason}").encode_utf16());
            return Ok(json!({"error": {"type": "InvalidPatternError", "message_utf16": message}}));
        }
        result => result?,
    };
    let matches: Vec<_> = result
        .matches
        .iter()
        .map(
            |found| json!({"line": found.line, "start": found.range.start, "end": found.range.end}),
        )
        .collect();
    Ok(json!({"matches": matches, "truncated": result.truncated}))
}

/// Each line's parts, as the reference's class names.
fn line_tokens(request: &Request) -> Result<Json, CoreError> {
    let document = formatted(request)?;
    let mut lines = Vec::new();
    for line in 0..document.line_count() {
        let tokens = document.line_tokens(line)?.map(|token| {
            let name = format!("{:?}", token.kind).to_lowercase();
            json!([name, token.range.start, token.range.end])
        });
        lines.push(tokens.collect::<Vec<_>>());
    }
    Ok(json!(lines))
}

fn tokenize(input: &[u16]) -> Result<Json, CoreError> {
    let scan = tokenize_utf16(input, &Limits::default())?;
    let tokens: Vec<_> = scan
        .tokens
        .iter()
        .map(|token| {
            let mut out =
                json!({"kind": token.kind, "start": token.span.start, "end": token.span.end});
            if let Some(value) = &token.value {
                out["value"] = json!([scalar(value)]);
            }
            if let Some(text) = &token.text {
                out["text_utf16"] = json!(text);
            }
            if token.bare {
                out["bare"] = json!(true);
            }
            out
        })
        .collect();
    Ok(json!({"tokens": tokens, "diagnostics": diagnostics(&scan.repairs)}))
}

fn parse(input: &[u16]) -> Result<Json, CoreError> {
    let document = parse_utf16(input, &ParseOptions::default())?;
    Ok(json!({
        "value": value(&project_value(&document)?),
        "diagnostics": diagnostics(document.repairs()),
        "structurallyRepaired": document.structurally_repaired(),
        "lineStarts": document.line_starts(),
    }))
}

fn pretty(input: &[u16], indent: Option<usize>) -> Result<Json, CoreError> {
    let document = parse_utf16(input, &ParseOptions::default())?;
    let mut options = FormatOptions::default();
    options.indent = indent.unwrap_or(options.indent);
    Ok(json!({
        "text": format(&document, &options)?.text().to_utf8()?,
        "diagnostics": diagnostics(document.repairs()),
        "structurallyRepaired": document.structurally_repaired(),
    }))
}

fn formatted(request: &Request) -> Result<FormattedDocument, CoreError> {
    let document = parse_utf16(&request.input, &ParseOptions::default())?;
    let mut options = FormatOptions::default();
    options.indent = request.options.indent.unwrap_or(options.indent);
    format(&document, &options)
}

fn path(segments: &[Units]) -> Vec<JsString> {
    segments
        .iter()
        .map(|segment| JsString::from_units(segment.0.clone()))
        .collect()
}
/// The reference's spelling of an absent line or row.
fn position(found: Option<usize>) -> Json {
    found.map_or(json!(-1), |line| json!(line))
}
fn text(units: &[u16]) -> Result<Json, CoreError> {
    JsString::from_units(units.to_vec())
        .to_utf8()
        .map(Json::from)
}
/// Rust refuses lines that hold no node, for which the reference invents data.
fn observed(result: Result<Json, CoreError>) -> Result<Json, CoreError> {
    match result {
        Err(CoreError::InvalidLine(_)) => Ok(json!("no node")),
        other => other,
    }
}

fn node_view(document: &FormattedDocument, line: usize) -> Result<Json, CoreError> {
    let node = document.tree_node(line)?;
    let count = node.child_count;
    let node_type = match node.node_type {
        NodeType::Object => "object",
        NodeType::Array => "array",
        NodeType::String => "string",
        NodeType::Number => "number",
        NodeType::Boolean => "boolean",
        NodeType::Null => "null",
    };
    // The words for a container are presentation, so they live here, not in the core.
    let preview = match (node.value, node.node_type, count) {
        (Some(value), ..) => text(value)?,
        (None, NodeType::Array, 0) => json!("empty"),
        (None, NodeType::Array, 1) => json!("1 item"),
        (None, NodeType::Array, _) => json!(format!("{count} items")),
        (None, _, 0) => json!("no properties"),
        (None, _, 1) => json!("1 property"),
        (None, ..) => json!(format!("{count} properties")),
    };
    Ok(json!({
        "line": line, "depth": node.depth, "type": node_type, "indexed": node.index.is_some(),
        "index": position(node.index), "preview": preview, "childCount": count,
        "expandable": node.expandable, "key_utf16": node.key.unwrap_or_default(),
    }))
}

fn node_lines(document: &FormattedDocument) -> Vec<usize> {
    (0..document.line_count())
        .filter(|&line| document.line(line).unwrap().kind != LineKind::Closer)
        .collect()
}

/// The fold state a `tree` or `graph` request asks for.
fn folded(document: &FormattedDocument, request: &Request) -> Result<Folds, CoreError> {
    let mut folds = Folds::new(document, ClosingLines::Hide)?;
    if let Some(depth) = request.collapse_depth {
        folds.collapse_below_depth(depth)?;
    }
    for &line in &request.toggle {
        folds.toggle(line)?;
    }
    Ok(folds)
}

fn tree(request: &Request) -> Result<Json, CoreError> {
    let document = formatted(request)?;
    let folds = folded(&document, request)?;
    let mut nodes = Vec::new();
    for line in node_lines(&document) {
        let mut node = node_view(&document, line)?;
        node["path_utf16"] = json!(document.path_for_line(line)?);
        node["subtree"] = text(document.subtree_text(line)?.units())?;
        nodes.push(node);
    }
    let mut queries = Vec::new();
    for segments in &request.paths {
        queries.push(position(document.line_for_path(&path(segments))?));
    }
    Ok(json!({
        "text": text(document.text().units())?, "nodes": nodes, "queries": queries,
        "visibleCount": folds.visible_count(),
        "visibleLines": folds.lines_at(0..usize::MAX).collect::<Vec<_>>(),
    }))
}

fn line_metadata(document: &FormattedDocument) -> Json {
    let lines: Vec<_> = (0..document.line_count())
        .map(|line| document.line(line).unwrap())
        .collect();
    let column =
        |read: fn(&jsonbro_core::Line) -> usize| -> Vec<usize> { lines.iter().map(read).collect() };
    json!({
        "starts": column(|line| line.span.start),
        "depths": column(|line| line.depth),
        "foldEnds": column(|line| line.fold_end.unwrap_or(0)),
        "kinds": column(|line| match line.kind {
            LineKind::Scalar => 0,
            LineKind::Object => 1,
            LineKind::Array => 2,
            LineKind::Closer => 3,
        }),
        "childCounts": column(|line| line.child_count),
        "keyStarts": column(|line| line.key.as_ref().map_or(0, |key| key.start)),
        "keyLengths": column(|line| line.key.as_ref().map_or(0, |key| key.len())),
        "ordinals": column(|line| line.ordinal),
        "count": lines.len(),
    })
}

fn document_model(request: &Request) -> Result<Json, CoreError> {
    let document = formatted(request)?;
    let asked = &request.queries;
    // A negative line becomes one that cannot exist.
    let lines = |lines: &[i64]| -> Vec<(i64, usize)> {
        lines
            .iter()
            .map(|&line| (line, usize::try_from(line).unwrap_or(usize::MAX)))
            .collect()
    };
    let subtree = |line| observed(document.subtree_text(line).and_then(|t| text(t.units())));
    let mut out = json!({"text": text(document.text().units())?});
    if asked.all_node_views {
        let views: Result<Vec<_>, _> = node_lines(&document)
            .into_iter()
            .map(|line| node_view(&document, line))
            .collect();
        out["nodes"] = json!(views?);
    }
    if let Some(asked) = &asked.node_lines {
        let mut found = Vec::new();
        for (line, index) in lines(asked) {
            found.push(json!({"line": line, "result": observed(node_view(&document, index))?}));
        }
        out["nodeQueries"] = json!(found);
    }
    if asked.all_line_metadata {
        out["lines"] = line_metadata(&document);
    }
    if let Some(asked) = &asked.paths {
        let mut found = Vec::new();
        for segments in asked {
            let segments = path(segments);
            let line = position(document.line_for_path(&segments)?);
            found.push(json!({"path_utf16": segments, "line": line}));
        }
        out["pathQueries"] = json!(found);
    }
    if let Some(asked) = &asked.path_for_lines {
        let mut found = Vec::new();
        for (line, index) in lines(asked) {
            let path = observed(document.path_for_line(index).map(|path| json!(path)))?;
            found.push(json!({"line": line, "path_utf16": path}));
        }
        out["linePaths"] = json!(found);
    }
    if asked.subtree_lines.is_some() || asked.all_subtrees {
        let every = node_lines(&document).into_iter().map(|line| line as i64);
        let asked = asked.subtree_lines.clone().unwrap_or(every.collect());
        let mut found = Vec::new();
        for (line, index) in lines(&asked) {
            found.push(json!({"line": line, "result": subtree(index)?}));
        }
        out["subtrees"] = json!(found);
    }
    if let Some(asked) = &asked.copy_paths {
        let mut found = Vec::new();
        for segments in asked {
            let segments = path(segments);
            let line = document.line_for_path(&segments)?;
            let index = line.unwrap_or(usize::MAX);
            found.push(json!({
                "path_utf16": segments, "line": position(line),
                "node": observed(node_view(&document, index))?, "subtree": subtree(index)?,
            }));
        }
        out["copyQueries"] = json!(found);
    }
    if asked.semantic_value {
        let parsed = parse_utf16(&request.input, &ParseOptions::default())?;
        out["semanticValue"] = json!(value(&project_value(&parsed)?));
    }
    if asked.diagnostics {
        let parsed = parse_utf16(&request.input, &ParseOptions::default())?;
        out["diagnostics"] = json!(diagnostics(parsed.repairs()));
    }
    Ok(out)
}

/// Run one fold action, addressed by path. Returns what the reference's method does.
fn act(document: &FormattedDocument, folds: &mut Folds, action: &Json) -> Result<Json, CoreError> {
    let line = match action.get("path") {
        Some(segments) => {
            let segments: Vec<Units> = serde_json::from_value(segments.clone()).unwrap();
            document.line_for_path(&path(&segments))?
        }
        None => None,
    }
    .unwrap_or(usize::MAX);
    let mut returned = Json::Null;
    match action["op"].as_str().unwrap() {
        "observe" => {}
        "togglePath" => folds.toggle(line)?,
        "exposePath" => returned = json!(folds.expose(line)?),
        "collapseBelowDepth" => {
            folds.collapse_below_depth(action["depth"].as_u64().unwrap() as usize)?;
        }
        "collapseAll" => folds.collapse_all()?,
        "expandAll" => folds.expand_all()?,
        other => panic!("unsupported fold action {other}"),
    }
    Ok(returned)
}

/// The fold state a `fold-model` or `graph-model` request starts from.
fn view(document: &FormattedDocument, options: &Options) -> Result<Folds, CoreError> {
    let closers = match options.hide_closers {
        Some(false) => ClosingLines::Show,
        _ => ClosingLines::Hide,
    };
    Folds::new(document, closers)
}

fn graph(folds: &Folds, budget: usize) -> Result<Json, CoreError> {
    let graph = folds.graph(budget)?;
    let nodes = graph.nodes.iter().map(|node| {
        json!({"line": node.line, "depth": node.depth,
            "collapsed": node.collapsed, "expandable": node.expandable})
    });
    let edges = graph.edges.iter();
    let edges = edges.map(|edge| json!({"from": edge.from, "to": edge.to}));
    Ok(json!({
        "nodes": nodes.collect::<Vec<_>>(), "edges": edges.collect::<Vec<_>>(),
        "truncated": graph.truncated,
    }))
}

fn graph_model(request: &Request) -> Result<Json, CoreError> {
    let document = formatted(request)?;
    let mut folds = view(&document, &request.options)?;
    for action in &request.actions {
        act(&document, &mut folds, action)?;
    }
    let mut budgets = Vec::new();
    for &budget in &request.options.budgets {
        let mut result = graph(&folds, budget)?;
        result["budget"] = json!(budget);
        if request.queries.depth_that_fits {
            result["depthThatFits"] = json!(document.depth_that_fits(budget)?);
        }
        budgets.push(result);
    }
    Ok(json!({ "budgets": budgets }))
}

fn fold_model(request: &Request) -> Result<Json, CoreError> {
    let document = formatted(request)?;
    let mut folds = view(&document, &request.options)?;
    let every = || 0..document.line_count();
    let mut states = Vec::new();
    for action in &request.actions {
        let returned = act(&document, &mut folds, action)?;
        let mut state = json!({
            "action": action, "returned": returned,
            "visibleCount": folds.visible_count(),
            "hiddenRangeCount": folds.hidden_range_count(),
            "visibleLines": folds.lines_at(0..usize::MAX).collect::<Vec<_>>(),
            "rows": every().map(|line| position(folds.row_at(line))).collect::<Vec<_>>(),
            "collapsed": every().map(|line| folds.is_collapsed(line)).collect::<Vec<_>>(),
            "foldHiding": every().map(|line| position(folds.fold_hiding(line))).collect::<Vec<_>>(),
        });
        if let Some(window) = &request.queries.window {
            state["window"] = json!(folds.lines_at(window.from..window.to).collect::<Vec<_>>());
        }
        states.push(state);
    }
    Ok(json!({"text": text(document.text().units())?, "states": states}))
}

fn json_value(text: &RawValue) -> Result<Value, CoreError> {
    let units: Vec<u16> = text.get().encode_utf16().collect();
    project_value(&parse_utf16(&units, &ParseOptions::default())?)
}
fn side(value: &Option<Box<RawValue>>, input: &Option<Units>) -> Result<Value, CoreError> {
    match (value, input) {
        (_, Some(input)) => project_value(&parse_utf16(&input.0, &ParseOptions::default())?),
        (Some(value), None) => json_value(value),
        // Serde reads a null as an absent option.
        (None, None) => project_value(&parse_utf16(&[], &ParseOptions::default())?),
    }
}

fn changes(request: &Request) -> Result<(Value, Vec<DiffOperation>), CoreError> {
    let old = side(&request.old_value, &request.old_input)?;
    let new = side(&request.new_value, &request.new_input)?;
    let mut options = DiffOptions::default();
    let strict = request.strict_mode.or(request.options.strict_mode);
    options.strict = strict.unwrap_or(options.strict);
    let budget = request.options.align_budget;
    options.array_align_budget = budget.unwrap_or(options.array_align_budget);
    let operations = compare(&old, &new, &options)?;
    Ok((old, operations))
}
fn change_wire(prefix: &[Units], operation: &DiffOperation) -> Json {
    let mut path: Vec<_> = prefix.iter().map(|segment| segment.0.clone()).collect();
    let mut kinds = vec!["key"; prefix.len()];
    for segment in &operation.path {
        path.push(segment.to_js_string().units().to_vec());
        kinds.push(match segment {
            PathSegment::Key(_) => "key",
            PathSegment::Index(_) => "index",
        });
    }
    let mut wire = json!({"path_utf16": path, "kinds": kinds});
    let (kind, old, new) = match &operation.change {
        Change::Added { value, anchor } => {
            if let Some(anchor) = anchor {
                wire["arrayAnchor"] = json!(anchor);
            }
            ("added", None, Some(value))
        }
        Change::Removed { old } => ("removed", Some(old), None),
        Change::Modified { old, new } => ("modified", Some(old), Some(new)),
    };
    wire["type"] = json!(kind);
    if let Some(old) = old {
        wire["oldValue"] = json!(value(old));
    }
    if let Some(new) = new {
        wire["newValue"] = json!(value(new));
    }
    wire
}
fn diff(request: &Request) -> Result<Json, CoreError> {
    let (_, operations) = changes(request)?;
    let wire = operations.iter().map(|op| change_wire(&request.path, op));
    Ok(json!({ "diffs": wire.collect::<Vec<_>>() }))
}
fn patched(request: &Request) -> Result<(Vec<DiffOperation>, Value), CoreError> {
    let (old, operations) = changes(request)?;
    let result = match &request.select {
        // A wrong list of changes must show up as such, not as a panic here.
        Some(select) => apply(
            &old,
            select.iter().filter_map(|&index| operations.get(index)),
        )?,
        None => apply(&old, &operations)?,
    };
    Ok((operations, result))
}
fn patch(request: &Request) -> Result<Json, CoreError> {
    let (operations, result) = patched(request)?;
    let wire = operations.iter().map(|op| change_wire(&[], op));
    Ok(json!({
        "diffs": wire.collect::<Vec<_>>(), "value": value(&result),
        // Nothing outside the result can change.
        "prototypeAdded_utf16": [],
    }))
}
/// Not in the oracle's own format: a patched document as `JSON.stringify` spells it.
fn patched_text(request: &Request) -> Result<Json, CoreError> {
    let (_, result) = patched(request)?;
    let text = format(&result.to_document()?, &FormatOptions::default())?;
    Ok(json!(text.text()))
}

fn anchor(diff: &HandMade) -> Result<Option<usize>, ()> {
    match &diff.array_anchor {
        Json::Null => Ok(None),
        anchor => Ok(Some(anchor.as_u64().ok_or(())? as usize)),
    }
}
/// The reference guesses what a segment is when it was not told. Rust cannot be left
/// guessing, so the same guess is made here.
fn typed(segment: &Units, kind: Option<&String>) -> PathSegment {
    let digits = !segment.0.is_empty() && segment.0.iter().all(|unit| (48..=57).contains(unit));
    if kind.map_or(digits, |kind| kind == "index") {
        let index = String::from_utf16(&segment.0).unwrap();
        PathSegment::Index(index.parse().unwrap())
    } else {
        JsString::from_units(segment.0.clone()).into()
    }
}
fn hand_made(request: &Request) -> Result<Json, CoreError> {
    let read = |value: &Option<Box<RawValue>>| match value {
        Some(value) => json_value(value),
        // Never looked at when applying.
        None => project_value(&parse_utf16(&[], &ParseOptions::default())?),
    };
    let mut operations = Vec::new();
    for diff in &request.diffs {
        let kinds = |index| diff.kinds.as_ref().map(|kinds| &kinds[index]);
        let path = diff.path.iter().enumerate();
        let path = path.map(|(index, segment)| typed(segment, kinds(index)));
        let (old, new) = (read(&diff.old_value)?, read(&diff.new_value)?);
        operations.push(DiffOperation {
            path: path.collect(),
            change: match diff.kind.as_str() {
                "added" => Change::Added {
                    value: new,
                    anchor: anchor(diff).unwrap(),
                },
                "removed" => Change::Removed { old },
                _ => Change::Modified { old, new },
            },
        });
    }
    let original = side(&request.original, &None)?;
    match apply(&original, &operations) {
        Err(CoreError::InvalidPatch(_)) => Ok(json!({"refused": true})),
        result => Ok(json!({"value": value(&result?), "prototypeAdded_utf16": []})),
    }
}

/// Not in the oracle's own format: the text and path a node is copied as.
fn copies(request: &Request) -> Result<Json, CoreError> {
    let document = formatted(request)?;
    let mut out = Vec::new();
    for line in node_lines(&document) {
        out.push(json!([
            document.value_text(line)?,
            format_path(&document.path_for_line(line)?),
        ]));
    }
    Ok(json!(out))
}

fn diagnostics(repairs: &[Repair]) -> Vec<Json> {
    repairs
        .iter()
        .map(|repair| {
            json!({
                "kind": repair.kind, "severity": repair.severity,
                "offset": repair.offset, "length": repair.length,
                "line": repair.position.line, "column": repair.position.column,
                "message_utf16": repair.message,
            })
        })
        .collect()
}

fn scalar(value: &Scalar) -> Json {
    match value {
        Scalar::Null => json!({"kind": "null"}),
        Scalar::Boolean(value) => json!({"kind": "boolean", "value": value}),
        Scalar::String(value) => json!({"kind": "string", "utf16": value}),
        Scalar::Number(value) if *value == 0.0 && value.is_sign_negative() => {
            json!({"kind": "number", "spelling": "-0"})
        }
        Scalar::Number(value) => json!({"kind": "number", "spelling": format_number(*value)}),
        Scalar::LongNumber(value) => json!({"kind": "number", "spelling": value.as_str()}),
    }
}

/// Flat nodes numbered exactly as the oracle's `valueWire` numbers them.
fn value(value: &Value) -> Vec<Json> {
    let mut nodes = vec![Json::Null];
    let mut pending: Vec<(ValueRef<'_>, usize)> = vec![(value.root(), 0)];
    while let Some((node, id)) = pending.pop() {
        let kind = match node.kind() {
            NodeKind::Scalar(value) => {
                nodes[id] = scalar(value);
                continue;
            }
            NodeKind::Object => "object",
            NodeKind::Array => "array",
        };
        let mut entries: Vec<Json> = Vec::new();
        for (key, child) in node.children() {
            let index = nodes.len();
            nodes.push(Json::Null);
            entries.push(key.map_or(json!(index), |key: &JsString| json!([key, index])));
            pending.push((child, index));
        }
        nodes[id] = json!({"kind": kind, "entries": entries});
    }
    nodes
}

/// Read a JSON string that may hold isolated surrogates.
///
/// `serde_json` hands those over as WTF-8 when asked for bytes: ordinary UTF-8
/// plus three-byte sequences for each isolated surrogate.
fn utf16<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u16>, D::Error> {
    struct Wtf8;
    impl Visitor<'_> for Wtf8 {
        type Value = Vec<u16>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a string")
        }
        fn visit_str<E: Error>(self, text: &str) -> Result<Vec<u16>, E> {
            Ok(text.encode_utf16().collect())
        }
        fn visit_bytes<E: Error>(self, bytes: &[u8]) -> Result<Vec<u16>, E> {
            let mut out = Vec::new();
            for chunk in bytes.utf8_chunks() {
                out.extend(chunk.valid().encode_utf16());
                // An isolated surrogate is ED xx xx, reported one byte at a time.
                for &byte in chunk.invalid() {
                    match byte {
                        0xed => out.push(0xd),
                        _ => {
                            let last = out.last_mut().ok_or_else(|| E::custom("not WTF-8"))?;
                            *last = (*last << 6) | u16::from(byte & 0x3f);
                        }
                    }
                }
            }
            Ok(out)
        }
    }
    deserializer.deserialize_bytes(Wtf8)
}
