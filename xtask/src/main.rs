//! The commands of the Handbuck repository.
//!
//! ```text
//! cargo xtask check           after every change
//! cargo xtask slow-check      before a phase or a fix is called done; it opens windows
//! cargo xtask build           the desktop app and the browser version, into dist/
//! cargo xtask generate-types  writes the TypeScript message types from the Rust ones
//! cargo xtask notice          writes NOTICE from the lock files
//! cargo xtask benchmark       measures the built app and page; --record keeps the numbers,
//!                             and --accept <measure> with it keeps a worse one the owner accepted
//! ```
//!
//! They are the same on macOS, Windows and Linux: no shell script, and no path built by joining
//! strings.

mod building;
mod checks;
mod dependencies;
mod layers;
mod licences;
mod tools;
mod types;

use std::process::ExitCode;

const USAGE: &str = "usage: cargo xtask <check | slow-check | build | generate-types | notice | benchmark [--record [--accept <measure>]…]>";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let rest: Vec<&str> = arguments.iter().skip(1).map(String::as_str).collect();
    let result = match (arguments.first().map(String::as_str), rest.as_slice()) {
        (Some("check"), []) => checks::check(),
        (Some("slow-check"), []) => checks::slow_check(),
        (Some("build"), []) => building::build(),
        (Some("generate-types"), []) => types::generate(),
        (Some("notice"), []) => licences::write_notice(),
        // The benchmark reads its own options, before it opens a window.
        (Some("benchmark"), options) => building::benchmark(options),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("\n{message}");
            ExitCode::FAILURE
        }
    }
}
