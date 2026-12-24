//! What must hold for any input. Shared by `tests/properties.rs`, which tries a fixed
//! number of cases, and `examples/fuzz.rs`, which tries as many as it is given time for.
//!
//! A case is its number: the same number always gives the same inputs.

use jsonbro_core::*;
use serde::de::IgnoredAny;

/// Xorshift. Not for anything that needs real randomness.
pub struct Random(u64);
impl Random {
    pub fn new(case: u64) -> Self {
        // Neighbouring numbers must not give similar cases.
        let mixed = (case ^ case >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        Self((mixed ^ mixed >> 27).wrapping_mul(0x94d0_49bb_1331_11eb) | 1)
    }
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % limit
    }
    fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }
    fn pick<'a, T: ?Sized>(&mut self, from: &[&'a T]) -> &'a T {
        from[self.below(from.len())]
    }
}

/// The last two identify records in arrays, which changes how those are compared.
const NAMES: &[&str] = &[
    "a",
    "b",
    "c",
    "0",
    "1",
    "01",
    "",
    "é",
    "😀",
    "a\\\"b",
    "\\ud800",
    "__proto__",
    "id",
    "name",
];
const SCALARS: &[&str] = &[
    "null",
    "true",
    "false",
    "0",
    "-0",
    "1",
    "1.50",
    "-12.5e3",
    "1e21",
    "5e-324",
    "1e400",
    "10e399",
    "12345678901234567890",
    "12345678901234567891",
    "\"\"",
    "\"a\"",
    "\"b c\"",
    "\"\\n\\\\\"",
    "\"\\udc00\"",
    "\"😀İΣ\"",
];
const PIECES: &[&str] = &[
    "{",
    "}",
    "[",
    "]",
    ":",
    ",",
    "\"",
    "'",
    "\\",
    "\n",
    "\r",
    " ",
    "a",
    "NaN",
    "None",
    "-",
    ".",
    "e5",
    "01",
    "//",
    "/*",
    "*/",
    "\u{feff}",
    "\\\"",
    "{\\\"a\\\":",
    "\u{0}",
    "null",
    "😀",
    ",{\"id\":7}",
    ",1",
    "+.12345678901234567890",
    "\"a\":[1],",
];
const PATTERNS: &[&str] = &[
    "a", ".", "\\w", "[^a-c]", "\\b", "(", ")", "(?:", "(?=", "(?<!", "(?<n>", "\\k<n>", "\\1",
    "|", "*", "+?", "{2,}", "^", "$", "é", "[", "]", "\\", "(?i:", "\\u{61}", "[]",
];

fn json(random: &mut Random, names: &[&str], depth: usize, out: &mut String) {
    // Mostly containers near the root, and mostly scalars far from it.
    let kind = match depth {
        0 if !random.chance(8) => 2 + random.below(5),
        0..=6 => random.below(7),
        _ => 0,
    };
    if kind < 2 {
        return out.push_str(random.pick(SCALARS));
    }
    let object = kind < 4;
    let records = kind == 6;
    out.push(if object { '{' } else { '[' });
    let first = random.below(3);
    for index in 0..random.below(5) {
        if index > 0 {
            out.push(',');
        }
        if object {
            out.push('"');
            out.push_str(random.pick(names));
            out.push_str("\":");
        } else if records {
            out.push_str(&format!("{{\"id\":{},\"a\":", first + index));
        }
        json(random, names, depth + 1, out);
        if records {
            out.push('}');
        }
    }
    out.push(if object { '}' } else { ']' });
}
/// A pattern that nearly always compiles.
fn pattern(random: &mut Random, depth: usize, out: &mut String) {
    for _ in 0..1 + random.below(3) {
        if depth < 3 && random.chance(4) {
            out.push_str(random.pick(&["(", "(?:", "(?=", "(?!", "(?<=", "(?<!"]));
            pattern(random, depth + 1, out);
            out.push(')');
            continue;
        }
        let atoms = &[
            "a", "1", ".", "\\w", "\\d", "\\s", "[^a-c]", "\"", "\\1", "\\W", "e", ":",
        ];
        out.push_str(random.pick(atoms));
        if random.chance(3) {
            out.push_str(random.pick(&["*", "+?", "?", "{2,}", "{1,2}?"]));
        }
        if random.chance(6) {
            out.push_str(random.pick(&["|", "\\b", "^", "$", "\\B"]));
        }
    }
}
/// Lists of lists of records, whose order counts in the outer list only.
fn record_lists(random: &mut Random) -> Vec<u16> {
    let mut lists = Vec::new();
    for _ in 0..1 + random.below(3) {
        let first = 1 + random.below(3);
        let mut records = vec![format!("{{\"id\":{first}}}")];
        if random.chance(2) {
            records.push(format!("{{\"id\":{}}}", 1 + (first + random.below(2)) % 3));
        }
        lists.push(format!("[{}]", records.join(",")));
    }
    units(&format!("[{}]", lists.join(",")))
}
fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}
/// Remove, repeat and insert parts.
fn damage(random: &mut Random, text: &mut Vec<u16>) {
    for _ in 0..random.below(6) {
        let from = random.below(text.len() + 1);
        let to = (from + random.below(8)).min(text.len());
        let part = match random.below(4) {
            0 => Vec::new(),
            1 => text[from..to].repeat(1 + random.below(3)),
            2 => vec![random.below(1 << 16) as u16],
            _ => units(random.pick(PIECES)),
        };
        text.splice(from..to, part);
    }
}
fn input(random: &mut Random) -> Vec<u16> {
    let names = &NAMES[..NAMES.len() - if random.chance(2) { 2 } else { 0 }];
    let mut text = String::new();
    if random.chance(4) {
        for _ in 0..random.below(40) {
            text.push_str(random.pick(PIECES));
        }
    } else {
        json(random, names, 0, &mut text);
    }
    if random.chance(20) {
        let nested = 1 + random.below(300);
        text = format!("{}{text}", random.pick(&["[", "{\"a\":"]).repeat(nested));
    }
    if random.chance(20) {
        // A document that was escaped as a string.
        text = text.replace('\\', "\\\\").replace('"', "\\\"");
    }
    let mut text = units(&text);
    if !random.chance(3) {
        damage(random, &mut text);
    }
    text
}

/// Check everything for one case, starting from `seed` text if given. Panics if a rule
/// does not hold.
pub fn check(case: u64, seed: Option<&[u16]>) {
    let random = &mut Random::new(case);
    let mut first = match seed {
        Some(seed) => seed.to_vec(),
        None => input(random),
    };
    if seed.is_some() {
        damage(random, &mut first);
    }
    let mut second = first.clone();
    if random.chance(3) {
        second = input(random);
    } else {
        damage(random, &mut second);
    }
    if seed.is_none() && random.chance(8) {
        [first, second] = [record_lists(random), record_lists(random)];
    }
    limits(random, &first);
    bytes(random);
    records(random);
    let [old, new] = [&first, &second].map(|text| read(text));
    let formatted = [&old, &new].map(|document| {
        let options = FormatOptions {
            indent: random.below(5),
            ..FormatOptions::default()
        };
        format(document, &options).unwrap()
    });
    text(&old, &formatted[0]);
    lines(random, &formatted[0], &old);
    // Lines and nodes of another document may not exist here, but do no harm.
    for id in [new.node_count(), usize::MAX] {
        assert_eq!(
            old.node(NodeId::from_index(id)).is_ok(),
            id < old.node_count()
        );
    }
    searches(random, &formatted[0]);
    changes(random, &old, &new);
}

fn read(text: &[u16]) -> Document {
    parse_utf16(text, &ParseOptions::default()).unwrap()
}
fn minified(document: &Document) -> JsString {
    minify(document, usize::MAX).unwrap()
}

/// Every limit is kept, and refuses nothing that fits.
fn limits(random: &mut Random, text: &[u16]) {
    let limits = Limits {
        max_input_units: random.below(200),
        max_nodes: random.below(20),
        max_depth: random.below(6),
        max_tokens: random.below(60),
        max_repairs: random.below(6),
    };
    let parse = |limits| parse_utf16(text, &ParseOptions { limits });
    match parse(limits.clone()) {
        Ok(document) => {
            assert!(text.len() <= limits.max_input_units);
            assert!(document.node_count() <= limits.max_nodes);
            assert!(nesting(&document) <= limits.max_depth);
            assert!(document.repairs().len() <= limits.max_repairs);
        }
        Err(CoreError::Limit(limit)) => {
            let set = match limit.resource {
                Resource::Input => limits.max_input_units,
                Resource::Nodes => limits.max_nodes,
                Resource::Depth => limits.max_depth,
                Resource::Tokens => limits.max_tokens,
                Resource::Repairs => limits.max_repairs,
                other => panic!("{other:?} has no limit here"),
            };
            assert_eq!(limit.limit, set);
            assert!(limit.requested.is_none_or(|requested| requested > set));
        }
        Err(error) => panic!("{error}"),
    }
    // Text that needs no repair is read once from start to end, so what it takes is known:
    // exactly that much is enough, and one less is not.
    let document = read(text);
    let duplicates = document.repairs().len();
    if only_duplicates(&document) && document.coordinate_space() == CoordinateSpace::Original {
        let tokens = tokenize_utf16(text, &Limits::default()).unwrap().tokens;
        type Field = fn(&mut Limits) -> &mut usize;
        let needs: [(Resource, usize, Field); 5] = [
            (Resource::Input, text.len(), |it| &mut it.max_input_units),
            (Resource::Nodes, document.node_count(), |it| {
                &mut it.max_nodes
            }),
            (Resource::Depth, nesting(&document), |it| &mut it.max_depth),
            (Resource::Tokens, tokens.len(), |it| &mut it.max_tokens),
            (Resource::Repairs, duplicates, |it| &mut it.max_repairs),
        ];
        for (resource, need, field) in needs {
            let mut limits = Limits::default();
            *field(&mut limits) = need;
            assert!(parse(limits.clone()).is_ok(), "{need} {resource:?}");
            if need > 0 {
                *field(&mut limits) = need - 1;
                let refused = matches!(parse(limits), Err(CoreError::Limit(limit)) if limit.resource == resource);
                assert!(refused, "one less than {need} {resource:?}");
            }
        }
    }
    let document = read(text);
    let max_output_units = random.below(100);
    let options = FormatOptions {
        max_output_units,
        ..FormatOptions::default()
    };
    match format(&document, &options) {
        Ok(formatted) => assert!(formatted.text().len() <= max_output_units),
        Err(error) => assert!(matches!(error, CoreError::Limit(_))),
    }
}

fn only_duplicates(document: &Document) -> bool {
    let mut repairs = document.repairs().iter();
    repairs.all(|repair| repair.kind == RepairKind::DuplicateKey)
}
/// How many containers are open at once.
fn nesting(document: &Document) -> usize {
    let mut depths = vec![0; document.node_count()];
    // Parents come before their children.
    for index in 0..depths.len() {
        let node = document.node(NodeId::from_index(index)).unwrap();
        let outside = node.parent().map_or(0, |parent| depths[parent.index()]);
        depths[index] = outside + usize::from(!matches!(node.kind(), NodeKind::Scalar(_)));
    }
    depths.into_iter().max().unwrap_or(0)
}

/// Bytes of any kind are read, or refused as invalid UTF-8.
fn bytes(random: &mut Random) {
    let names = NAMES;
    let mut text = String::new();
    json(random, names, 0, &mut text);
    let mut bytes = text.into_bytes();
    for _ in 0..random.below(4) {
        let at = random.below(bytes.len() + 1);
        bytes.insert(at, random.below(256) as u8);
    }
    let options = ParseOptions::default();
    let valid = std::str::from_utf8(&bytes).is_ok();
    match parse_bytes(&bytes, Utf8Policy::Strict, &options) {
        Err(CoreError::InvalidUtf8 { .. }) => assert!(!valid),
        result => assert!(valid && result.is_ok()),
    }
    parse_bytes(&bytes, Utf8Policy::Replace, &options).unwrap();
    parse_records_bytes(&bytes, Utf8Policy::Replace, &options).unwrap();
}

/// Every line that is not blank is a record of its own, without its line end.
fn records(random: &mut Random) {
    let mut lines = Vec::new();
    for _ in 0..random.below(5) {
        let line = random.pick(&["", " ", "1", "\"abc", "{\"a\":[1]}", "[", "'é'", "\t2"]);
        lines.push(line.to_string());
    }
    let ends = ["\n", "\r\n"][random.below(2)];
    let text = lines.join(ends) + random.pick(&["", ends]);
    let records = parse_records(&text, &ParseOptions::default()).unwrap();
    let mut records = records.iter();
    let mut offset = 0;
    for (index, line) in lines.iter().enumerate() {
        if !line.trim().is_empty() {
            let record = records.next().expect("a record for this line");
            assert_eq!((record.line, record.offset), (index + 1, offset));
            assert_eq!(record.document.source().units(), units(line));
        }
        offset += units(line).len() + ends.len();
    }
    assert!(records.next().is_none());
}

/// Output is JSON, and formatting it again changes nothing. Several roots, which only a
/// comma outside every bracket gives, are written one after another as the reference does,
/// and that is not JSON.
fn text(document: &Document, formatted: &FormattedDocument) {
    if document.roots().len() != 1 {
        return;
    }
    assert_eq!(
        *minified(document).units(),
        without_spaces(formatted.text().units())
    );
    let deep = formatted_depth(formatted) > 100;
    for text in [&minified(document), formatted.text()] {
        // serde_json refuses deeper documents.
        if !deep {
            let result = serde_json::from_str::<IgnoredAny>(&text.to_utf8().unwrap());
            assert!(result.is_ok(), "{result:?}");
        }
        let again = read(text.units());
        assert!(only_duplicates(&again));
        assert_eq!(minified(&again), minified(document));
        assert_eq!(
            project_value(&again).unwrap(),
            project_value(document).unwrap()
        );
    }
    let indent = formatted.line(1).ok().map(|line| {
        let text = &formatted.text().units()[line.span];
        text.iter().take_while(|&&unit| unit == 0x20).count()
    });
    let options = FormatOptions {
        indent: indent.unwrap_or(2),
        ..FormatOptions::default()
    };
    let again = format(&read(formatted.text().units()), &options).unwrap();
    assert_eq!(again.text(), formatted.text());
}
/// Text without the spaces and line ends outside its strings.
fn without_spaces(text: &[u16]) -> Vec<u16> {
    let (mut quoted, mut escaped) = (false, false);
    let mut out = text.to_vec();
    out.retain(|&unit| {
        let keep = quoted || unit != 0x20 && unit != 0x0a;
        quoted ^= unit == 0x22 && !escaped;
        escaped = quoted && unit == 0x5c && !escaped;
        keep
    });
    out
}
fn formatted_depth(formatted: &FormattedDocument) -> usize {
    let depths = (0..formatted.line_count()).map(|line| formatted.line(line).unwrap().depth);
    depths.max().unwrap()
}

/// Lines, paths, tokens and folds agree with each other.
fn lines(random: &mut Random, document: &FormattedDocument, source: &Document) {
    let count = document.line_count();
    let value = project_value(source).unwrap();
    let mut folds = Folds::new(document, ClosingLines::Hide).unwrap();
    for _ in 0..random.below(12) {
        let line = random.below(count + 2);
        // A line that does not fold, or does not exist, is left alone.
        folds.toggle(line).unwrap();
        if line >= count {
            assert!(document.tree_node(line).is_err() && document.line_tokens(line).is_err());
            continue;
        }
        let text = document.line_text(line).unwrap();
        let mut end = 0;
        let mut kinds = Vec::new();
        for token in document.line_tokens(line).unwrap() {
            assert!(end <= token.range.start && token.range.start < token.range.end);
            assert!(text[end..token.range.start].iter().all(|&unit| unit == 32));
            end = token.range.end;
            kinds.push(token.kind);
        }
        assert_eq!(end, text.len(), "something is left without a token");
        let facts = document.line(line).unwrap();
        source.node(facts.node).unwrap();
        if facts.kind == LineKind::Closer {
            assert_eq!(
                document.path_for_line(line),
                Err(CoreError::InvalidLine(line))
            );
        } else if source.roots().len() == 1 {
            node(document, source, line, &kinds, &value);
        }
        // Doing it twice undoes it, and once is enough to see that it did something.
        let before: Vec<_> = folds.lines_at(0..usize::MAX).collect();
        let open = !folds.is_collapsed(line);
        folds.toggle(line).unwrap();
        if document.tree_node(line).is_ok_and(|node| node.expandable) {
            assert_eq!(folds.is_collapsed(line), open);
        }
        folds.toggle(line).unwrap();
        assert!(folds.lines_at(0..usize::MAX).eq(before));
    }
    let visible: Vec<_> = folds.lines_at(0..usize::MAX).collect();
    assert_eq!(visible.len(), folds.visible_count());
    assert!(visible.is_sorted());
    if source.roots().len() == 1 {
        graph(&folds, &visible, random.below(2 * visible.len() + 2));
        depths(document, &mut folds, random.below(count + 2));
    }
}
/// Opening down to a depth shows every node down to it, and as many as asked for fit.
fn depths(document: &FormattedDocument, folds: &mut Folds, budget: usize) {
    let nodes = (0..document.line_count()).filter_map(|line| document.tree_node(line).ok());
    let depths: Vec<_> = nodes.map(|node| node.depth).collect();
    let shown = |depth| depths.iter().filter(|&&own| own <= depth).count();
    let fits = document.depth_that_fits(budget).unwrap();
    for depth in [fits, fits + 1] {
        folds.collapse_below_depth(depth).unwrap();
        assert_eq!(folds.visible_count(), shown(depth));
        // What a depth collapsed can be opened by itself, and the other way round.
        let collapsed = folds.is_collapsed(0);
        folds.toggle(0).unwrap();
        assert_eq!(folds.is_collapsed(0), collapsed != (depths.len() > 1));
    }
    assert!(fits == 0 || shown(fits) <= budget);
    assert!(shown(fits + 1) > budget || shown(fits) == depths.len());
}
/// One line as a tree node, and the way to it.
fn node(
    document: &FormattedDocument,
    source: &Document,
    line: usize,
    tokens: &[LineTokenKind],
    value: &Value,
) {
    let node = document.tree_node(line).unwrap();
    if node.key.is_none() && tokens[0] == LineTokenKind::Key {
        // By contract, a name this long is not recorded.
        assert!(document.line_text(line).unwrap().len() > 65_535);
        return;
    }
    let path = document.path_for_line(line).unwrap();
    assert_eq!(path.len(), node.depth);
    let last = node.index.map(|index| index.to_string().as_str().into());
    assert_eq!(path.last(), node.key.as_ref().or(last.as_ref()));
    assert_eq!(tokens[0] == LineTokenKind::Key, node.key.is_some());
    let first = tokens[if node.key.is_some() { 2 } else { 0 }];
    let expected = match node.node_type {
        NodeType::Object => LineTokenKind::Brace,
        NodeType::Array => LineTokenKind::Bracket,
        NodeType::String => LineTokenKind::String,
        NodeType::Number => LineTokenKind::Number,
        NodeType::Boolean => LineTokenKind::Boolean,
        NodeType::Null => LineTokenKind::Null,
    };
    assert_eq!(first, expected);

    let found = document.line_for_path(&path).unwrap();
    if repeated(document, line) {
        // Of equal names the first is found, and below it there may be nothing.
        assert!(found.is_none_or(|found| found < line));
        return;
    }
    assert_eq!(found, Some(line));
    // Later equal names replace this one's value, but not where none is on the way.
    if last_of_its_names(document, line) {
        let part = part_at(value, &path).expect("the path exists");
        let text = document.value_text(line).unwrap();
        assert_ne!(text.units()[0], 0x20);
        assert!(node.value.is_none_or(|value| value == text.units()));
        let copied = read(text.units());
        assert!(only_duplicates(&copied));
        let part = part.to_value().unwrap();
        assert_eq!(project_value(&copied).unwrap(), part);
        let name = node
            .key
            .map_or(Vec::new(), |key| units(&format!("{}: ", key.to_json())));
        let whole = document.subtree_text(line).unwrap();
        assert_eq!(whole.units(), [&name, text.units()].concat());
        // Where nothing was repaired, the node's place in the source holds the same.
        if only_duplicates(source) {
            let id = document.line(line).unwrap().node;
            let span = source.node(id).unwrap().span().unwrap();
            let original = read(&source.coordinate_text().units()[span.start..span.end]);
            assert!(only_duplicates(&original));
            assert_eq!(project_value(&original).unwrap(), part);
        }
    }
}
fn part_at<'a>(value: &'a Value, path: &[JsString]) -> Option<ValueRef<'a>> {
    let mut part = value.root();
    for segment in path {
        let mut children = part.children().enumerate();
        let next = children.find(|(index, (key, _))| match key {
            Some(key) => *key == segment,
            None => JsString::from(index.to_string()) == *segment,
        });
        part = next?.1 .1;
    }
    Some(part)
}
/// Whether an earlier property has the same name, here or in a container around this line.
fn repeated(document: &FormattedDocument, line: usize) -> bool {
    same_names(document, line).any(|(own, other)| other < own)
}
fn last_of_its_names(document: &FormattedDocument, line: usize) -> bool {
    !same_names(document, line).any(|(own, other)| other > own)
}
/// This line and those around it, each with every property of the same name beside it.
fn same_names(
    document: &FormattedDocument,
    line: usize,
) -> impl Iterator<Item = (usize, usize)> + '_ {
    let parent = |line| document.line(line).unwrap().parent;
    let around = std::iter::successors(Some(line), move |&line| parent(line));
    around.flat_map(move |own| {
        let key = document.tree_node(own).unwrap().key;
        let others = (0..document.line_count()).filter(move |&other| {
            key.is_some()
                && other != own
                && parent(other) == parent(own)
                && document.tree_node(other).is_ok_and(|node| node.key == key)
        });
        others.map(move |other| (own, other))
    })
}
/// A graph is what is on view, or as much of it as the budget allows.
fn graph(folds: &Folds, visible: &[usize], budget: usize) {
    let graph = folds.graph(budget).unwrap();
    let lines: Vec<_> = graph.nodes.iter().map(|node| node.line).collect();
    assert_eq!(graph.truncated, budget > 0 && budget < visible.len());
    assert_eq!(lines.len(), budget.min(visible.len()));
    assert!(lines.is_sorted_by(|a, b| a < b));
    assert!(lines.iter().all(|line| visible.binary_search(line).is_ok()));
    assert_eq!(graph.edges.len(), lines.len().saturating_sub(1));
    let links = graph.edges.iter().map(|edge| (edge.from, edge.to));
    assert!(links.is_sorted_by(|a, b| a < b));
    for edge in &graph.edges {
        let depth = |line| graph.nodes[lines.binary_search(&line).unwrap()].depth;
        assert_eq!(depth(edge.from) + 1, depth(edge.to));
    }
}

/// Any pattern gives matches in order, or a typed error.
fn searches(random: &mut Random, document: &FormattedDocument) {
    let mut term = String::new();
    if random.chance(3) {
        for _ in 0..1 + random.below(8) {
            term.push_str(random.pick(PATTERNS));
        }
    } else {
        pattern(random, 0, &mut term);
    }
    let mut options = SearchOptions {
        match_case: random.chance(2),
        regex: random.chance(2),
        scope: *random.pick(&[&SearchScope::All, &SearchScope::Keys, &SearchScope::Values]),
        max_matches: random.below(300),
        max_work: 20_000,
    };
    match document.search(&term.as_str().into(), &options) {
        Ok(result) => {
            assert!(result.matches.len() <= options.max_matches);
            let positions = result
                .matches
                .iter()
                .map(|found| (found.line, found.range.start, found.range.end));
            let mut last = (0, 0);
            for (line, start, end) in positions {
                assert!((line, start) >= last && start < end);
                last = (line, end);
            }
            in_scope(document, &term.as_str().into(), &options, &result);
        }
        Err(error) => {
            assert!(options.regex, "plain text cannot fail");
            assert!(matches!(
                error,
                CoreError::InvalidPattern(_) | CoreError::Limit(_)
            ));
        }
    }
    // Plain text finds a part of any line, where it is or earlier.
    let line = random.below(document.line_count());
    let text = document.line_text(line).unwrap();
    let from = random.below(text.len());
    let part = text[from..from + 1 + random.below(text.len() - from)].to_vec();
    options = SearchOptions {
        match_case: true,
        ..SearchOptions::default()
    };
    let spelled: String = part.iter().map(|unit| format!("\\u{unit:04x}")).collect();
    let found = document
        .search(&JsString::from_units(part), &options)
        .unwrap();
    let first = &found.matches[0];
    assert!((first.line, first.range.start) <= (line, from));
    // A pattern that spells the same text finds the same.
    options.regex = true;
    let same = document.search(&spelled.as_str().into(), &options).unwrap();
    assert_eq!(same.matches, found.matches);
}
/// A scope keeps the matches inside one name or one value, and leaves out the rest.
fn in_scope(
    document: &FormattedDocument,
    term: &JsString,
    options: &SearchOptions,
    result: &SearchResult,
) {
    let all = SearchOptions {
        scope: SearchScope::All,
        max_matches: usize::MAX,
        ..options.clone()
    };
    // The work limit can stop a search that a full result had stopped sooner.
    let Ok(all) = document.search(term, &all) else {
        return;
    };
    let inside = |found: &&SearchMatch| {
        let mut tokens = document.line_tokens(found.line).unwrap();
        let token = tokens.find(|token| {
            token.range.start <= found.range.start && found.range.end <= token.range.end
        });
        let scope = token.and_then(|token| match token.kind {
            LineTokenKind::Key => Some(SearchScope::Keys),
            LineTokenKind::String
            | LineTokenKind::Number
            | LineTokenKind::Boolean
            | LineTokenKind::Null => Some(SearchScope::Values),
            _ => None,
        });
        options.scope == SearchScope::All || scope == Some(options.scope)
    };
    let expected = all.matches.iter().filter(inside).take(options.max_matches);
    assert!(result.matches.iter().eq(expected));
    let total = all.matches.iter().filter(inside).count();
    assert_eq!(result.truncated, total >= options.max_matches.max(1));
}

/// Comparing and applying agree with each other.
fn changes(random: &mut Random, old: &Document, new: &Document) {
    let [old, new] = [old, new].map(|document| project_value(document).unwrap());
    let options = DiffOptions {
        strict: false,
        array_align_budget: *random.pick(&[&0, &10, &1_000_000]),
        ..DiffOptions::default()
    };
    let none: &[DiffOperation] = &[];
    assert_eq!(compare(&old, &old, &options).unwrap(), none);
    assert_eq!(compare(&old, &reordered(&old), &options).unwrap(), none);
    let operations = compare(&old, &new, &options).unwrap();
    let applied = apply(&old, &operations).unwrap();
    // Both ways, or a kind of change that is never reported would go unseen here too.
    let left = compare(&applied, &new, &options).unwrap().len()
        + compare(&new, &applied, &options).unwrap().len();
    if left > 0 {
        // Records matched by identity keep their old order. Lists that hold such lists are
        // matched by content, in which that order counts (OBS-004). Nothing else may differ.
        assert_eq!(unordered(applied.root()), unordered(new.root()));
    }
    for operation in &operations {
        if let Change::Removed { old: was } | Change::Modified { old: was, .. } = &operation.change
        {
            let path: Vec<_> = operation
                .path
                .iter()
                .map(PathSegment::to_js_string)
                .collect();
            let part = part_at(&old, &path).expect("the old value has this path");
            assert_eq!(part.to_value().unwrap(), *was);
        }
    }
    // Strict comparison leaves out additions and nothing else.
    let strict = DiffOptions {
        strict: true,
        ..options.clone()
    };
    let mut kept = operations.clone();
    kept.retain(|operation| !matches!(operation.change, Change::Added { .. }));
    assert_eq!(compare(&old, &new, &strict).unwrap(), kept);
    let mut chosen: Vec<_> = operations
        .iter()
        .filter(|_| random.chance(2))
        .cloned()
        .collect();
    let partly = apply(&old, &chosen).unwrap();
    // What was patched is still a document.
    let text = minified(&partly.to_document().unwrap());
    assert_eq!(
        compare(
            &project_value(&read(text.units())).unwrap(),
            &partly,
            &options
        )
        .unwrap(),
        none
    );
    // Changes to another document may not fit, which is an error and nothing worse.
    if chosen.len() > 1 {
        let (from, to) = (random.below(chosen.len()), random.below(chosen.len()));
        let path = chosen[from].path.clone();
        chosen[to].path = path;
    }
    if let Some(operation) = chosen.last_mut() {
        match random.below(4) {
            0 => operation.path.push(PathSegment::Index(random.below(9))),
            1 => operation
                .path
                .push(PathSegment::Key(JsString::from("a").into())),
            2 => drop(operation.path.pop()),
            _ => {}
        }
    }
    match apply(&new, &chosen) {
        Ok(value) => drop(value.to_document().unwrap()),
        Err(error) => assert!(matches!(
            error,
            CoreError::InvalidPatch(_) | CoreError::InvalidPath
        )),
    }
}
/// A value's text without the order of names, and of objects in lists.
fn unordered(value: ValueRef<'_>) -> String {
    let mut parts: Vec<_> = value
        .children()
        .map(|(key, child)| match key {
            Some(key) => format!("{}:{}", key.to_json(), unordered(child)),
            None => unordered(child),
        })
        .collect();
    let objects = |(_, child): (_, ValueRef)| matches!(child.kind(), NodeKind::Object);
    match value.kind() {
        NodeKind::Object => {
            parts.sort();
            format!("{{{}}}", parts.join(","))
        }
        NodeKind::Array => {
            if value.children().all(objects) {
                parts.sort();
            }
            format!("[{}]", parts.join(","))
        }
        NodeKind::Scalar(_) => {
            let document = value.to_value().unwrap().to_document().unwrap();
            minified(&document).to_utf8().unwrap()
        }
    }
}
/// The same value with the names of every object in the opposite order.
fn reordered(value: &Value) -> Value {
    enum Part<'a> {
        Text(String),
        Value(ValueRef<'a>),
    }
    let mut out = String::new();
    let mut pending = vec![Part::Value(value.root())];
    while let Some(part) = pending.pop() {
        let value = match part {
            Part::Text(text) => {
                out.push_str(&text);
                continue;
            }
            Part::Value(value) => value,
        };
        let (open, close) = match value.kind() {
            NodeKind::Object => ("{", "}"),
            NodeKind::Array => ("[", "]"),
            NodeKind::Scalar(_) => {
                let document = value.to_value().unwrap().to_document().unwrap();
                out.push_str(&minified(&document).to_utf8().unwrap());
                continue;
            }
        };
        out.push_str(open);
        pending.push(Part::Text(close.into()));
        let mut children: Vec<_> = value.children().collect();
        // The last one pushed is written first.
        if matches!(value.kind(), NodeKind::Array) {
            children.reverse();
        }
        for (index, (key, child)) in children.into_iter().enumerate() {
            if index > 0 {
                pending.push(Part::Text(",".into()));
            }
            pending.push(Part::Value(child));
            if let Some(key) = key {
                pending.push(Part::Text(format!("{}:", key.to_json())));
            }
        }
    }
    project_value(&read(&units(&out))).unwrap()
}
