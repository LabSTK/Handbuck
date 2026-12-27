# 0002 — Licences are checked by the xtask, not by cargo-deny

**Date:** 2026-12-24
**Status:** accepted
**Decided by:** the session that built P00. The allowed list is the owner's to change.

## The question

P00 asks for a check that fails on a licence that is not on an allowed list, for crates and for npm
packages, and for a `NOTICE` that lists what the app and the page contain. The design named
cargo-deny among the checks.

## The options

1. **cargo-deny for crates, and something else for npm packages.** cargo-deny knows licence
   expressions well. It is one more tool to install on every building machine in an exact version,
   it knows nothing about npm, and it does not write `NOTICE`. Its other checks, for known flaws and
   for banned crates, need a database fetched from the network.
2. **One check in the xtask for both.** About 250 lines of Rust that read `cargo metadata` and
   `package-lock.json`, evaluate the licence expressions (`OR`, `AND`, `WITH`, brackets, and the
   older `MIT/Apache-2.0`), and write `NOTICE` from the same data. No tool to install, nothing
   fetched, the same on three systems.

## The decision

Option 2. Both lock files already hold every licence, so the check is small, and one allowed list
then covers crates and packages. A hundred lines of our own were preferred to a tool that does half
of it.

## What follows

- `xtask/src/licences.rs` holds the allowed list, the check and the writer of `NOTICE`.
- The check is part of `cargo xtask check`, not only of `slow-check`: it takes a fraction of a
  second, and it also fails when `NOTICE` is out of date.
- `NOTICE` lists the crates linked into the desktop app on any of the three systems, the crates in
  the WebAssembly core, and the npm packages the interface is built from.
- Since 0.1.1 the two lists of crates are asked of `cargo tree` for each package alone.
  `cargo metadata` resolves the workspace as one, so `NOTICE` named `ts-rs`, which only the xtask
  uses, in the app and in the page. The check of licences still covers every crate of the lock
  file.
- **MPL-2.0 is on the allowed list.** Tauri brings five crates under it for parsing HTML and CSS
  (`cssparser`, `selectors` and their helpers), and the bundler brings its own under it at build
  time. MPL-2.0 asks that changes to the library's own files stay open; Handbuck does not change
  them. If the owner wants it off the list, Tauri cannot be used as it is.
- Nothing checks dependencies for known security flaws. That needs a database from the network;
  it is left for the phase that prepares a release.
