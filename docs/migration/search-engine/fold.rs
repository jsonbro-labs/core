use fix::{Flags, Regex};
use std::io::Write;
fn main() {
    let all: Vec<u16> = (0..=65535u16).collect();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let f = Flags { icase: true, ..Flags::default() };
    let hits = |re: &Regex| -> Vec<usize> { re.find_from_ucs2(&all, 0).map(|m| m.start()).collect() };
    let half: Option<bool> = std::env::args().nth(1).map(|a| a == "class");
    for class in [false, true] {
        if half.is_some_and(|h| h != class) { continue }
        for c in 0..65536u32 {
            let p = if class { format!("[\\u{c:04x}]") } else { format!("\\u{c:04x}") };
            let h = hits(&Regex::from_unicode(p.chars().map(u32::from), f).unwrap());
            if h != [c as usize] { writeln!(out, "{class} {c} {h:?}").unwrap(); }
        }
    }
    for p in ["\\w","\\W","\\d","\\D","\\s","\\S",".","[a-z]","[^a-z]","[A-Z]","[\\w]","[^\\w]","[\\W]","[^\\W]","[\\u0000-\\u007f]","[^\\u0000-\\u007f]","[à-ÿ]","[^à-ÿ]","[α-ω]","[а-я]","(?=\\w)[^]","\\b[^]"] {
        let h = hits(&Regex::from_unicode(p.chars().map(u32::from), f).unwrap());
        writeln!(out, "set {p} {h:?}").unwrap();
    }
}
