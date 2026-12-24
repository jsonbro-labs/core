//! The same harness as `oracle_wire`, as a WebAssembly module without imports.
//!
//! The host asks for room with `input`, writes requests there, one per line, calls `run`,
//! and reads as many bytes as it returns from `output`. Driven by
//! `tools/verify/differential.mjs --wasm`.

#[path = "../tests/support/wire.rs"]
mod wire;

use std::cell::RefCell;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Make room for the requests. Returns where to write them.
#[no_mangle]
pub extern "C" fn input(length: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|input| {
        *input = vec![0; length];
        input.as_mut_ptr()
    })
}

/// Execute the requests. Returns the length of the output.
#[no_mangle]
pub extern "C" fn run() -> usize {
    let requests = INPUT.take();
    let mut out = Vec::new();
    for line in requests.split(|&byte| byte == b'\n') {
        if line.is_empty() {
            continue;
        }
        let request: wire::Request = serde_json::from_slice(line).unwrap();
        let result = wire::execute(&request).expect("operation is not implemented");
        let result = result.unwrap_or_else(|error| serde_json::json!({"error": error}));
        serde_json::to_writer(&mut out, &result).unwrap();
        out.push(b'\n');
    }
    let length = out.len();
    OUTPUT.set(out);
    length
}

/// Where the output is, until the next `run`.
#[no_mangle]
pub extern "C" fn output() -> *const u8 {
    OUTPUT.with_borrow(|output| output.as_ptr())
}
