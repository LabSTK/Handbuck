# Changelog

Every version of Handbuck, newest first. A `0.x` version promises nothing: a format, a setting or a
command may change between any two of them. The documents themselves are plain Markdown and are
never at risk from that.

## 0.1.1 — 2026-12-27

The fixes from the review of 0.1.0. No document is read yet.

- The browser version says "The core of Handbuck did not answer." when its core cannot be loaded.
  Before, it showed "Version …" for ever. A request to the core now fails when the core cannot be
  reached (`docs/spec/bridge.md`).
- There are two builds. `cargo xtask build` makes the debug build in `dist/debug/`.
  `cargo xtask build --release` makes the release build in `dist/release/`, which holds none of the
  code that reports to the benchmarks and to the tests. The builds are no longer in `dist/` itself.
- The built app and the built page no longer carry the home folder of the machine they were built
  on.
- The page has an icon, so a browser no longer asks for a `favicon.ico` that is not there.
- `NOTICE` lists only what the app and the page contain: nine entries are gone, `ts-rs` among them.
- A benchmark number is compared with the lowest one recorded for it on the machine, and one slow
  run no longer widens the noise. A worse number is recorded only when the owner accepts it:
  `cargo xtask benchmark --record --accept <measure>`.
- The layer rules catch every spelling of the file system, the network and other programs in the
  core, and read the shell's own source for the network.
- A conformance case must say what it protects, and both runners read exactly `case.json`.
- Tests that could not fail were made able to fail, and the generated corpus is pinned by a hash.

## 0.1.0 — 2026-12-24

The foundation. No document is read yet.

- The desktop app opens a window that shows the version of the core.
- The browser version shows the same, with the core as WebAssembly in a worker.
- `cargo xtask check`, `cargo xtask slow-check` and `cargo xtask build`.
- The `Bridge` between the interface and the core, with one request, "about".
- A content security policy in the app and in the page: no inline script, no other origin.
- The interface is written with Preact.
- The first numbers for the empty app and the empty page, in `docs/speed.md`.
