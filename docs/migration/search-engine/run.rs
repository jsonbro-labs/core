use std::io::{BufRead, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
#[derive(serde::Deserialize)]
struct Q { p: Vec<u32>, i: bool, s: Vec<Vec<u16>> }
macro_rules! next {
    (run_fix, $re:ident, $s:ident, $at:ident) => { { let mut fuel = 2_000_000u64; $re.find_ucs2_limited($s, $at, &mut fuel) } };
    (run_orig, $re:ident, $s:ident, $at:ident) => { Ok::<_, ()>($re.find_from_ucs2($s, $at).next()) };
}
macro_rules! engine { ($m:ident, $name:ident) => {
fn $name(q: &Q) -> serde_json::Value {
    let f = $m::Flags { icase: q.i, ..Default::default() };
    match catch_unwind(AssertUnwindSafe(|| {
        let re = match $m::Regex::from_unicode(q.p.iter().copied(), f) { Ok(r) => r, Err(e) => return serde_json::json!({"error": e.to_string()}) };
        let mut all: Vec<Vec<(usize, usize)>> = vec![];
        for s in &q.s {
            let (mut at, mut out) = (0, vec![]);
            while at <= s.len() { let Some(m) = (match next!($name, re, s, at) { Ok(m) => m, Err(()) => return serde_json::json!("limit") }) else { break };
                if m.range().is_empty() { at += 1; continue } // as locateRegex: lastIndex++
                out.push((m.start(), m.end())); at = m.end(); }
            all.push(out); }
        serde_json::json!(all)
    })) { Ok(v) => v, Err(_) => serde_json::json!("panic") }
} } }
engine!(orig, run_orig); engine!(fix, run_fix);
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let fixed = std::env::args().nth(1).as_deref() == Some("fix");
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for l in std::io::stdin().lock().lines() { let q: Q = serde_json::from_str(&l.unwrap()).unwrap();
        writeln!(out, "{}", { let a = run_fix(&q); if fixed || a == "limit" { a } else { run_orig(&q) } }).unwrap(); out.flush().unwrap(); }
}
