# Conformance cases

A conformance case says what must come of an input, as files, and nothing about how. The native
core and the WebAssembly core run the same cases. That is how the desktop app and the browser
version are shown to agree.

## A case

A case is a folder in `conformance/cases/`. Its name is the name of the case.

| File | What it is |
|---|---|
| `case.json` | `{ "kind": "…", "protects": "…" }`. The kind says what is done with the input. `protects` says, in a sentence, what the case is there for. Both are required, and the file has exactly this name |
| `input.*` | The input, whatever its ending. Exactly one file |
| `expected.*` | The bytes that must result. Exactly one file |

The result is compared with `expected.*` **byte for byte**. A line ending or a last empty line that
differs is a failure. Git is told never to convert a byte under `conformance/` (`.gitattributes`),
and an editor must not add a line ending to a file that has none.

## Kinds

| Kind | Input | Expected |
|---|---|---|
| `request` | One request of the `Bridge`, as it would be sent ([bridge.md](bridge.md)) | The response, as the core writes it: JSON on one line, with no line ending |

The kinds for rendering (a document, and the HTML it must give) and for edits (a document, an
operation, and the bytes that must result) are added by the phase that builds the document model.

A kind the core does not know is a failure. It is never skipped.

## A case that is not well formed

Both runners refuse to run any case when one of them is not well formed, and say which and why in
the same words:

| What is wrong | What the runner says |
|---|---|
| The folder has no file named `case.json` | `case NAME: there is no case.json` |
| `case.json` is not JSON | `case NAME: case.json is not JSON` |
| `case.json` has no `kind`, or it is not text | `case NAME: case.json names no kind` |
| `case.json` has no `protects`, or it is empty or not text | `case NAME: case.json does not say what the case protects` |
| There is not exactly one `input.*`, or not exactly one `expected.*` | `case NAME: expected one file named input.*` |

## Who runs them

| Core | Run by | Part of |
|---|---|---|
| Native | `crates/handbuck-core/tests/conformance.rs` | `cargo xtask check` |
| WebAssembly, in Chrome | `tests/built/conformance.test.mjs`, through the built page's own worker file | `cargo xtask slow-check` |

Both ask the same function of the core, `handbuck_core::conformance::produce(kind, input)`, and
compare its output themselves. The two runners are tested on a stand-in for the core, with cases
that must fail: `conformance/runner.test.mjs`, and the tests in
`crates/handbuck-core/src/conformance.rs`.

## Adding a case

Make the folder with its three files, and run `cargo xtask check`. A case needs no code.
