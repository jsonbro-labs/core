//! Development harness for differential checks; not a product interface.
//!
//! Reads one JSON request per line and writes one oracle-format result per line.
//! Driven by `tools/verify/differential.mjs`.

#[path = "../tests/support/wire.rs"]
mod wire;

use std::io::{self, BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let request: wire::Request = serde_json::from_str(&line?)?;
        let result = wire::execute(&request).ok_or("operation is not implemented")?;
        // Never expected, so it fails the comparison, which names the case.
        let result = result.unwrap_or_else(|error| serde_json::json!({"error": error}));
        serde_json::to_writer(&mut out, &result)?;
        out.write_all(b"\n")?;
    }
    Ok(out.flush()?)
}
