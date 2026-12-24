//! Measures each part of the library on generated documents.
//!
//! ```sh
//! cargo run --release --example bench -- [megabytes] [rounds]
//! cargo run --release --example bench -- document <megabytes> [damaged|changed]
//! ```
//!
//! The first form prints one line per part: its name, the first and the median time in
//! milliseconds, and two amounts of memory in megabytes. One is the most it had asked for
//! at once beyond its inputs. That counts both copies of a buffer that grows, and space
//! never written to, so the process uses less, often about half. The other is what the
//! result keeps.
//! The second prints a document, for measuring something else on the same input:
//! `tools/verify/performance.mjs` compares with the original TypeScript.

use jsonbro_core::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

/// Counts what is allocated.
struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
fn grew(size: usize) {
    PEAK.fetch_max(LIVE.fetch_add(size, Relaxed) + size, Relaxed);
}
// SAFETY: everything is passed on to the system allocator as it came.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.dealloc(at, layout);
    }
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // Both may exist while the contents move.
        grew(size);
        LIVE.fetch_sub(layout.size(), Relaxed);
        System.realloc(at, layout, size)
    }
}
#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Valid,
    /// Every record needs four repairs.
    Damaged,
    /// One record in 100 has another value, and one in 500 is gone.
    Changed,
}

/// Records of 12 nodes in about 120 bytes, so 12 MB hold about a million nodes.
fn document(bytes: usize, kind: Kind) -> String {
    let mut out = String::with_capacity(bytes + 200);
    out.push('[');
    for id in 0.. {
        if out.len() >= bytes {
            break;
        }
        if kind == Kind::Changed && id % 500 == 7 {
            continue;
        }
        if id > 0 {
            out.push(',');
        }
        let hash = id * 7919 % 100_003;
        let score = if kind == Kind::Changed && id % 100 == 3 {
            0
        } else {
            hash
        };
        let (quote, on, comma) = if kind == Kind::Damaged {
            ("'", "True", ",")
        } else {
            ("\"", "true", "")
        };
        write!(
            out,
            "{{\"id\":{id},\"name\":{quote}user {hash}{quote},\"on\":{on},\"score\":{score}.5,\
             \"tags\":[\"x{}\",\"y\",null],\"at\":{{\"lat\":{}.25,\"lon\":-{}.75,\"zone\":\"é{}\"{comma}}}}}",
            id % 13,
            id % 90,
            id % 180,
            id % 24,
        )
        .unwrap();
    }
    out.push(']');
    out
}

struct Bench {
    rounds: usize,
}
impl Bench {
    fn measure<T>(&self, name: &str, mut run: impl FnMut() -> T) -> T {
        let live = LIVE.load(Relaxed);
        PEAK.store(live, Relaxed);
        let mut times = Vec::new();
        let mut result = None;
        for _ in 0..self.rounds {
            drop(result.take());
            let start = Instant::now();
            result = Some(black_box(run()));
            times.push(start.elapsed().as_secs_f64() * 1e3);
        }
        let first = times[0];
        times.sort_by(f64::total_cmp);
        let since = |bytes: usize| bytes.saturating_sub(live) as f64 / 1e6;
        println!(
            "{name}\t{first:.3}\t{:.3}\t{:.0}\t{:.0}",
            times[times.len() / 2],
            since(PEAK.load(Relaxed)),
            since(LIVE.load(Relaxed)),
        );
        result.unwrap()
    }
}

fn main() -> Result<(), CoreError> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let argument = |index: usize| arguments.get(index).map(String::as_str);
    let megabytes = |index| argument(index).map_or(12.0, |text| text.parse::<f64>().unwrap());
    if argument(0) == Some("document") {
        let kind = match argument(2) {
            Some("damaged") => Kind::Damaged,
            Some("changed") => Kind::Changed,
            _ => Kind::Valid,
        };
        print!("{}", document((megabytes(1) * 1e6) as usize, kind));
        return Ok(());
    }
    let bytes = (megabytes(0) * 1e6) as usize;
    let rounds = argument(1).map_or(10, |text| text.parse().unwrap());
    let bench = Bench { rounds };
    let [text, damaged, changed] =
        [Kind::Valid, Kind::Damaged, Kind::Changed].map(|kind| document(bytes, kind));
    let options = ParseOptions::default();
    let format_options = FormatOptions::default();

    let parsed = bench.measure("parse", || parse(&text, &options).unwrap());
    bench.measure("parse and repair", || parse(&damaged, &options).unwrap());
    let formatted = bench.measure("format", || format(&parsed, &format_options).unwrap());
    bench.measure("parse and format", || {
        format(&parse(&text, &options).unwrap(), &format_options).unwrap()
    });
    bench.measure("parse to a value", || {
        project_value(&parse(&text, &options).unwrap()).unwrap()
    });
    bench.measure("repair and format", || {
        format(&parse(&damaged, &options).unwrap(), &format_options).unwrap()
    });
    bench.measure("minify", || minify(&parsed, usize::MAX).unwrap());
    let old = bench.measure("value", || project_value(&parsed).unwrap());
    let nodes = parsed.node_count();
    drop(parsed);
    let mut folds = bench.measure("open a view", || {
        Folds::new(&formatted, ClosingLines::Hide).unwrap()
    });
    bench.measure("collapse all", || folds.collapse_below_depth(1).unwrap());
    folds.expand_all()?;
    let middle = folds.visible_count() / 2;
    bench.measure("read 60 rows", || {
        let rows = folds.lines_at(middle..middle + 60);
        rows.map(|line| formatted.tree_node(line).unwrap().child_count)
            .sum::<usize>()
    });
    bench.measure("graph of 2000", || {
        folds.graph(Graph::DEFAULT_BUDGET).unwrap()
    });
    let search = |term: &str, regex| {
        let options = SearchOptions {
            regex,
            max_matches: usize::MAX,
            ..SearchOptions::default()
        };
        formatted.search(&term.into(), &options).unwrap()
    };
    bench.measure("search text", || search("user 99", false));
    bench.measure("search regex", || search(r"user \d*77\b", true));
    let new = project_value(&parse(&changed, &options)?)?;
    let diff_options = DiffOptions::default();
    let operations = bench.measure("compare", || compare(&old, &new, &diff_options).unwrap());
    bench.measure("apply", || apply(&old, &operations).unwrap());
    eprintln!(
        "{} bytes, {nodes} nodes, {} lines, {} changes, {rounds} rounds",
        text.len(),
        formatted.line_count(),
        operations.len()
    );
    Ok(())
}
