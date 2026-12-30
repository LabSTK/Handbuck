# Handbuck

**Nothing here is usable yet.** This repository holds the foundation of an app that is still being
built: a window that shows a version number, the model of a document inside the core
([docs/spec/document-model.md](docs/spec/document-model.md)), and the checks every later step is
held to. It cannot open a document.

## What Handbuck is going to be

A fast app for projects whose documents are plain Markdown files that any text editor, IDE or AI
agent can read and write. It will show a document rendered and let a person fix it in place without
being able to break it. It will show what an agent or another tool changes the moment it happens,
and let a person review those changes and approve them. It will run on macOS, Windows and Linux,
and as the same interface in a Chromium browser, from one Rust core and one web interface.

The name is handbook + buck, a male deer.

## The two priorities

Everything is judged by these two first, and every step of the work is gated on both.

| Priority | In one sentence | Where it is tracked |
|---|---|---|
| **Speed** | It opens in about a second, shows an outside change in under 100 ms, never makes typing wait, and is still fast after a day left open | [docs/speed.md](docs/speed.md) |
| **Trust** | The files stay your own plain Markdown: nothing changes that was not edited, nothing it does not understand is lost, no outside change is overwritten, and nothing in a document can run code or call out | [docs/trust.md](docs/trust.md) |

## The parts

| Part | Where | What it is |
|---|---|---|
| The core | `crates/handbuck-core` | A Rust library that holds everything true about a document. No window, no Tauri |
| The core for the browser | `crates/handbuck-wasm` | The same Rust as WebAssembly |
| The shell | `app/src-tauri` | A small Tauri program: the window and the system's web view |
| The interface | `ui` | A web app in TypeScript, the same in the desktop app and in a browser |

The interface reaches the core through the `Bridge` ([docs/spec/bridge.md](docs/spec/bridge.md)):
through Tauri in the desktop app, and through a worker that holds the WebAssembly in a browser.

## Building and checking

It needs Rust (the version in `rust-toolchain.toml`, with the `wasm32-unknown-unknown` target),
Node (the version in `.node-version`), the `wasm-bindgen` command-line tool in exactly the version
`Cargo.lock` names, and for the tests a Chrome that is already installed.

```bash
npm install
```

```bash
cargo xtask check
```

```bash
cargo xtask build
```

| Command | What it does |
|---|---|
| `cargo xtask check` | The fast checks, to run after every change |
| `cargo xtask slow-check` | Everything in `check`, then it builds the app and the page, drives both and measures them. **It opens windows on the screen** |
| `cargo xtask build` | Builds the debug build of the desktop app and of the browser version into `dist/debug/` |
| `cargo xtask build --release` | Builds the release build into `dist/release/`, and checks it |
| `cargo xtask benchmark` | Measures the core by itself and what is in `dist/debug/`. It opens windows too |

So far the desktop app is built on macOS only.

The fuzz runs of `slow-check` try new texts each time: the command takes a seed from the clock,
prints it and hands it to the tests. To repeat a run, give it that seed:

```bash
HANDBUCK_FUZZ_SEED=123456789 cargo xtask slow-check
```

### The two builds

| Build | What it holds | Where | Built by |
|---|---|---|---|
| Debug | The app and the page with the code that reports to the benchmark harness and to the tests that drive them | `dist/debug/` | `cargo xtask build`, `slow-check` |
| Release | The app and the page without any of that code | `dist/release/` | `cargo xtask build --release`, and nothing else |

Both are optimised alike and differ only in that code, so a number measured on the debug build
holds for the release build. The release build cannot report, so it is checked by what it does not
hold and by a start of its page; the `Bridge` contract and the benchmarks run on the debug build.

## Licence

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE). To report a security problem, see
[SECURITY.md](SECURITY.md).
