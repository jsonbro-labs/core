use jsonbro_core::{format_number, tokenize_utf16, JsString, Limits, Scalar};
use serde_json::{json, Value};
use std::io::{self, Read};

fn scalar_wire(value: &Scalar) -> Value {
    match value {
        Scalar::Null => json!([{"kind":"null"}]),
        Scalar::Boolean(value) => json!([{"kind":"boolean","value":value}]),
        Scalar::String(value) => json!([{"kind":"string","utf16":value.units()}]),
        Scalar::Number(value) => {
            let spelling = if *value == 0.0 && value.is_sign_negative() {
                "-0".into()
            } else {
                format_number(*value)
            };
            json!([{"kind":"number","spelling":spelling}])
        }
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    match command.as_deref().and_then(|s| s.to_str()) {
        Some("quote") => {
            let value = args.next().ok_or("quote requires a UTF-8 argument")?;
            let text = value.to_str().ok_or("argument is not UTF-8")?;
            println!("{}", JsString::from(text).to_json());
        }
        Some("tokenize" | "tokenize-utf16" | "quote-utf16") => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input)?;
            let utf16 = if command.as_deref().is_some_and(|s| s == "tokenize") {
                input.encode_utf16().collect()
            } else {
                serde_json::from_str::<Vec<u16>>(&input)?
            };
            if command.as_deref().is_some_and(|s| s == "quote-utf16") {
                println!("{}", JsString::from_units(utf16).to_json());
                return Ok(());
            }
            let result = tokenize_utf16(&utf16, &Limits::default())?;
            let tokens: Vec<_> = result.tokens.iter().map(|t| {
                let mut out = json!({"kind":t.kind,"start":t.span.start,"end":t.span.end});
                if let Some(value) = &t.value { out["value"] = scalar_wire(value); }
                if let Some(text) = &t.text { out["text_utf16"] = json!(text.units()); }
                if t.bare { out["bare"] = json!(true); }
                out
            }).collect();
            let diagnostics: Vec<_> = result.repairs.iter().map(|r| json!({
                "kind":r.kind,"severity":r.severity,"offset":r.offset,"length":r.length,
                "line":r.position.line,"column":r.position.column,"message_utf16":r.message.units()
            })).collect();
            println!("{}", json!({"tokens":tokens,"diagnostics":diagnostics}));
        }
        Some("--version") => println!("jsonbro-cli {}", env!("CARGO_PKG_VERSION")),
        _ => println!("JSONBro development CLI\n  quote <text>\n  quote-utf16 < code-unit-array.json\n  tokenize < input.json\n  tokenize-utf16 < code-unit-array.json\n  --version\nSee docs/migration/PLAN.md for feature status."),
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(2);
    }
}
