//! Tries the rules in `tests/support/properties.rs` on as many inputs as time allows.
//!
//! ```sh
//! cargo run --release --example fuzz -- [seconds] [first-case]
//! cargo run --release --example fuzz -- case <number>
//! ```
//!
//! Half of the cases start from the inputs of the pinned fixtures. A rule that does not
//! hold stops the run with the number of its case, which the second form runs again.
//! There is no coverage guidance: the generator knows the syntax instead.

#[path = "../tests/support/properties.rs"]
mod properties;

use serde_json::Value as Json;
use std::panic::catch_unwind;
use std::path::Path;
use std::time::{Duration, Instant};

/// Every text in the fixtures' requests.
fn corpus(directory: &Path, out: &mut Vec<Vec<u16>>) {
    let mut entries: Vec<_> = std::fs::read_dir(directory).unwrap().flatten().collect();
    entries.sort_by_key(|entry| entry.path());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            corpus(&path, out);
            continue;
        }
        let fixture: Json = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        for name in ["input", "oldInput", "newInput"] {
            match &fixture["request"][name] {
                Json::String(text) => out.push(text.encode_utf16().collect()),
                Json::Array(units) => {
                    let units = units.iter().filter_map(Json::as_u64);
                    out.push(units.map(|unit| unit as u16).collect());
                }
                _ => {}
            }
        }
    }
}

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let number = |index: usize| arguments.get(index).map(|text| text.parse().unwrap());
    let mut seeds = Vec::new();
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    corpus(&tests, &mut seeds);
    let check = |case: u64| {
        let seed = case
            .is_multiple_of(2)
            .then(|| &seeds[case as usize / 2 % seeds.len()][..]);
        properties::check(case, seed);
    };
    if arguments.first().is_some_and(|first| first == "case") {
        return check(number(1).expect("the number of a case"));
    }
    let time = Duration::from_secs(number(0).unwrap_or(60));
    let first = number(1).unwrap_or(0);
    let start = Instant::now();
    let mut case = first;
    while start.elapsed() < time {
        if catch_unwind(|| check(case)).is_err() {
            eprintln!("failed: cargo run --release --example fuzz -- case {case}");
            std::process::exit(1);
        }
        case += 1;
    }
    println!(
        "{} cases from {first} in {} s, {} fixture texts, no failures",
        case - first,
        time.as_secs(),
        seeds.len()
    );
}
