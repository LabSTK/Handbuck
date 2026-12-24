//! The core of Handbuck for the browser.
//!
//! The same Rust as the desktop app links natively, built as WebAssembly and run in a worker.
//! This crate adds nothing of its own to the core's behaviour: it hands bytes in and out.
//! `BrowserFiles` is added here in P03.

use wasm_bindgen::prelude::wasm_bindgen;

/// The `Bridge` in the browser: one request as JSON in, one response as JSON out.
#[wasm_bindgen]
pub fn handle_request(request: &str) -> String {
    handbuck_core::bridge::handle_json(request)
}

/// Runs the input of one conformance case through the core. `undefined` means the core does not
/// know that kind of case.
#[wasm_bindgen]
pub fn conformance_produce(kind: &str, input: &[u8]) -> Option<Vec<u8>> {
    handbuck_core::conformance::produce(kind, input)
}
