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
| `edit` | A document and operations, as JSON: `{ "document": "…", "operations": [{ "start", "end", "text", "author", "revision" }] }`, with positions in UTF-16 code units ([document-model.md](document-model.md), "Edit cases") | The document's bytes after every operation, exactly: a byte-order mark, the line endings and a missing last line ending are part of what is compared. Or `refused N CODE` for the first operation that is refused, `refused document CODE`, or `bad_case`, each with no line ending |

| `render` | A document, as its bytes ([markdown-profile.md](markdown-profile.md)) | The HTML of every piece of the document in order, each followed by one `\n`. A piece is a top-level block or a run of them; a block that shows nothing, such as a link definition, gives an empty line. Or `refused document CODE`, with no line ending, when the bytes are no document |
| `render_captions` | The same | The same, with the setting that shows the title of an image as a caption |
| `outline` | The same | The outline as JSON on one line, with no line ending: `{"headings":[{"level","text","name","block"}],"spots":[{"name","block"}]}`, where `block` is the place of the top-level block in the document, counted from 0 |

The rendering cases are written for Handbuck, by hand
([decision 0006](../adr/0006-the-rendering-cases-are-our-own.md)). The HTML of a piece may hold
line endings of its own, inside a code block for one; the expected file is therefore read as
bytes and not as lines.

The document of an edit case is written inside JSON so that the case stays one input file. A
`\r\n`, a byte-order mark (`\ufeff`) and an emoji are then visible in the file and cannot be
changed by an editor that saves it.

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
