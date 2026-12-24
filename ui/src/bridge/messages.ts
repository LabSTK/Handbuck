// Generated from crates/handbuck-core/src/bridge.rs by `cargo xtask generate-types`.
// Do not edit: `cargo xtask check` fails when this file and the Rust types differ.

export type Request = { "type": "about", };

export type Response = { "type": "about", version: string, } | { "type": "error", code: ErrorCode, };

export type ErrorCode = "bad_request";
