# Changelog

Every version of Handbuck, newest first. A `0.x` version promises nothing: a format, a setting or a
command may change between any two of them. The documents themselves are plain Markdown and are
never at risk from that.

## 0.1.0 — 2026-12-24

The foundation. No document is read yet.

- The desktop app opens a window that shows the version of the core.
- The browser version shows the same, with the core as WebAssembly in a worker.
- `cargo xtask check`, `cargo xtask slow-check` and `cargo xtask build`.
- The `Bridge` between the interface and the core, with one request, "about".
- A content security policy in the app and in the page: no inline script, no other origin.
- The interface is written with Preact.
- The first numbers for the empty app and the empty page, in `docs/speed.md`.
