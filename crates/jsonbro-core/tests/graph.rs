//! Graph contracts beyond the pinned goldens: structure, budgets and cost.

use jsonbro_core::{
    format, parse, ClosingLines, Folds, FormatOptions, FormattedDocument, Graph, GraphEdge,
    NodeType, ParseOptions,
};
use std::time::{Duration, Instant};

fn formatted(text: &str) -> FormattedDocument {
    let document = parse(text, &ParseOptions::default()).unwrap();
    format(&document, &FormatOptions::default()).unwrap()
}
fn lines(graph: &Graph) -> Vec<usize> {
    graph.nodes.iter().map(|node| node.line).collect()
}

const MIXED: &str = r#"{"a":[1,{"b":[[],2]},3],"c":{"d":{"e":0}},"f":4}"#;

#[test]
fn every_budget_gives_one_connected_tree_in_document_order() {
    let text = formatted(MIXED);
    for closers in [ClosingLines::Show, ClosingLines::Hide] {
        let folds = Folds::new(&text, closers).unwrap();
        let all = folds.graph(usize::MAX).unwrap();
        assert!(!all.truncated);
        for budget in 0..=all.nodes.len() + 1 {
            let graph = folds.graph(budget).unwrap();
            assert_eq!(graph.nodes.len(), budget.min(all.nodes.len()));
            assert_eq!(graph.truncated, (1..all.nodes.len()).contains(&budget));
            let shown = lines(&graph);
            assert!(shown.windows(2).all(|pair| pair[0] < pair[1]));
            // Each node but the root hangs from its own container, exactly once.
            let mut linked: Vec<_> = graph.edges.iter().map(|edge| edge.to).collect();
            linked.sort_unstable();
            assert_eq!(linked, shown.get(1..).unwrap_or_default());
            for &GraphEdge { from, to } in &graph.edges {
                assert_eq!(text.line(to).unwrap().parent, Some(from));
                assert!(shown.contains(&from));
            }
        }
    }
}

#[test]
fn siblings_are_kept_before_anything_below_them() {
    let text = formatted(r#"{"a":{"x":1},"b":{"y":2},"c":3}"#);
    let folds = Folds::new(&text, ClosingLines::Hide).unwrap();
    assert_eq!(lines(&folds.graph(4).unwrap()), [0, 1, 4, 7]);
    assert_eq!(lines(&folds.graph(5).unwrap()), [0, 1, 2, 4, 7]);
}

#[test]
fn a_closed_container_hides_its_children_without_counting_as_truncated() {
    let text = formatted(r#"[[1,2],[3]]"#);
    let mut folds = Folds::new(&text, ClosingLines::Hide).unwrap();
    folds.toggle(1).unwrap();
    let graph = folds.graph(4).unwrap();
    assert_eq!(lines(&graph), [0, 1, 5, 6]);
    assert!(graph.nodes[1].collapsed && graph.nodes[1].expandable && !graph.truncated);
}

#[test]
fn the_depth_that_fits_is_the_deepest_that_does() {
    let text = formatted(MIXED);
    let mut folds = Folds::new(&text, ClosingLines::Hide).unwrap();
    for budget in 1..15 {
        let depth = text.depth_that_fits(budget).unwrap();
        folds.collapse_below_depth(depth).unwrap();
        let shown = folds.graph(budget).unwrap();
        assert!(!shown.truncated, "budget {budget}");
        folds.collapse_below_depth(depth + 1).unwrap();
        let deeper = folds.graph(budget).unwrap();
        assert!(deeper.truncated || deeper.nodes.len() == shown.nodes.len());
    }
    assert_eq!(text.depth_that_fits(0).unwrap(), 0);
    assert_eq!(text.depth_that_fits(usize::MAX).unwrap(), 5);
    assert_eq!(formatted("1").depth_that_fits(1).unwrap(), 1);
}

#[test]
fn only_the_root_on_line_zero_is_drawn() {
    let text = formatted("[1],[2,3]");
    let folds = Folds::new(&text, ClosingLines::Hide).unwrap();
    assert_eq!(lines(&folds.graph(9).unwrap()), [0, 1]);
    // The empty array shares its line with the object, which takes it over.
    let text = formatted(r#"[],{"a":1}"#);
    assert_eq!(text.tree_node(0).unwrap().node_type, NodeType::Object);
    let folds = Folds::new(&text, ClosingLines::Hide).unwrap();
    assert_eq!(lines(&folds.graph(9).unwrap()), [0, 1]);
}

#[test]
fn the_depth_that_fits_counts_every_root() {
    // The first root alone would fit at depth one.
    let text = formatted("[[1]],[2,3,4,5]");
    assert_eq!(text.depth_that_fits(2).unwrap(), 0);
}

#[test]
fn work_follows_the_budget_not_the_document() {
    let wide = formatted(&format!("[{}]", vec!["[1]"; 400_000].join(",")));
    let deep = formatted(&"[".repeat(5_000));
    let folds = Folds::new(&wide, ClosingLines::Hide).unwrap();
    let start = Instant::now();
    for _ in 0..1_000 {
        assert!(folds.graph(10).unwrap().truncated);
    }
    // Visiting every child each time would be 4 * 10^8 steps.
    assert!(start.elapsed() < Duration::from_secs(1));
    let folds = Folds::new(&deep, ClosingLines::Hide).unwrap();
    assert_eq!(folds.graph(usize::MAX).unwrap().nodes.len(), 5_000);
}
