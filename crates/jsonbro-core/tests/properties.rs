//! Rules that hold for any input, on a fixed set of generated ones.
//!
//! `cargo run --release --example fuzz` tries many more.

#[path = "support/properties.rs"]
mod properties;

#[test]
fn rules_hold_for_generated_documents() {
    for case in 0..1000 {
        properties::check(case, None);
    }
}
