use jsonbro_core::JsString;
fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("quote") => match args.next() {
            Some(text)=>println!("{}",JsString::from(text).to_json()),
            None=>{eprintln!("quote requires a string argument");std::process::exit(2);}
        },
        Some("--version")=>println!("jsonbro-cli {}",env!("CARGO_PKG_VERSION")),
        _=>println!("JSONBro development CLI\n  quote <text>  Encode a UTF-8 argument as a JSON string\n  --version\nEngine migration is in progress; see docs/migration/PLAN.md."),
    }
}
