# Trust

Handbuck works on a person's own documents, in a folder that other tools and agents also write to,
and it opens documents that other people wrote. This page lists what it must never do, how each is
prevented, and what of that is built. Every change updates the lines it touched.

**As of 0.1.2 no file is read.** The core has the model of a document, so the lines about a
document's bytes hold at the level of the model: for text handed to the core, not yet for a file.
The lines about running code and calling out have their first part: the policy of the page, and
the proof that the empty app and the empty page reach nothing but themselves. Most other lines
are "not built yet".

## What must never happen

| # | Never | How it is prevented | Status |
|---|---|---|---|
| T1 | Opening, looking at or saving a document without an edit changes a byte of it | The document in memory is the file's own text, never a tree written back. A save happens only when there is an operation. Line endings, a byte-order mark and the last line's ending are kept as found | **In part (0.1.2), in the model.** A document is its text in one string, made from the bytes without a copy and never written back from a tree. What was found in it (the line ending in use, mixed endings, a byte-order mark, whether the last line ends) is read from the text and nothing normalises it. For every text, the top-level blocks and the gaps are the text's bytes again. Tests: `text.rs` and `blocks.rs` in `crates/handbuck-core/src/document/`; the properties in `tests/document_properties.rs`; `tests/corpus.rs` over the 2,223 documents of the corpus, with every variant of line ending and the byte-order mark. Reading and saving a file are not built yet |
| T2 | An edit changes bytes outside the place it was made | Every edit is the replacement of one source range. A property test edits every block of every corpus document and compares the rest byte for byte | **In part (0.1.2), in the model.** One function applies an operation, and it replaces one range. Tests: a property applies an operation to any range of any generated text, compares every byte outside it and undoes it; `tests/corpus.rs` deletes every block of every corpus document, at every depth, and compares the rest byte for byte, except that in the nine documents of 20,000 lines it is every top-level block and every tenth block inside one; the edit cases in `conformance/cases/` give the same bytes in the native core and, in `slow-check`, in the WebAssembly core. A fault planted for it (an operation that turns `\r\n` into `\n` elsewhere) failed eleven tests and two cases. The commands that edit are not built yet |
| T3 | Something the app does not understand is dropped, hidden or rewritten | Unknown syntax is shown as source. The app writes canonical Markdown only for text it was asked to write | Not built yet |
| T4 | A change made outside the app is overwritten by a save | A save writes only if the file is still what the app last read; otherwise the two are merged first. Two changes to the same block are a conflict for that block, shown to the person; the file keeps the outside change until they decide | Not built yet |
| T5 | A half-written file is left behind, or shown | Writing goes to a temporary file in the same folder, then a rename. A file that is being written by someone else is read again until two reads agree | Not built yet |
| T6 | A document runs code | Raw HTML is shown through a fixed list of allowed tags and attributes. No script, no event handler, no `javascript:` address survives. The page has a content security policy that forbids inline script. Diagrams are drawn in their strict mode | **In part (0.1.0).** The content security policy is in place in the app and in the page: no inline script, no origin but the page's own. Tests: `tests/built/calls-nothing-but-itself.test.mjs` tries an inline script in the built app and in the built page and sees the policy refuse it; it reads both policies as written; it finds no script inside the built HTML. The layer check fails on HTML put on the page by the interface (`xtask/src/layers.rs`, with a planted fault). The allowed list for raw HTML is not built yet: no document is shown |
| T7 | Opening a document makes the app call out | Remote images are not loaded until the person allows them for the project. There is no telemetry and no update check. A link opens in the system's browser only on a click, with its address shown | **In part (0.1.0).** The built app loads nothing but itself and its policy refuses a connection to another origin (`tests/built/calls-nothing-but-itself.test.mjs`). The desktop app links none of the fourteen network clients that layer rule 4 names, on the system it is built on, and the shell's own source names no network interface of the standard library (`xtask/src/layers.rs`, rule 4, each with a planted fault; since 0.1.1 the rule also reads the shell's source). Images and links are not built yet |
| T8 | The app writes outside the project and its own data folder | Every path is resolved and checked against the project's folder before a write. A link out of the project (a symbolic link, `..`) is not followed for writing | Not built yet. The app writes no file. **The debug build** has one exception that is not for people: started by the benchmark harness, it appends its report to the file the harness names (`benchmarks/README.md`). **The release build has no exception** (since 0.1.1): it reads no variable of the harness, has no command for a report and no permission for one, and `cargo xtask build --release` fails if its program or its page holds any of that code (`tests/release/holds-no-measuring-code.test.mjs`) |
| T9 | A file makes the app crash, hang or eat the machine | Limits on size and nesting, checked before the work. A file that is not text is said to be so. Every error of a reader becomes an error code with the file's name | **In part (0.1.2), in the model.** Bytes over 50 MB, bytes that are not UTF-8 and text with a NUL are no document: `document_too_large` with both numbers, `not_a_text_document`. Nesting past 100 levels does not refuse the document: what is deeper is one block shown as its source, with `nesting_too_deep`. An operation is refused with a code and leaves the document alone. The sentences for the three codes are in the catalogue and name the file (`ui/src/messages.test.ts`). Tests: `tests/hostile.rs` (ten thousand nested quotes, fifty thousand of each mark a parser works hard on, one line of 50 MB, 50 MB of short lines, a picture, UTF-16); the fuzz runs of `tests/document_properties.rs`, sixty thousand texts with a fixed seed. Checking a file's size before it is read is not built yet |
| T10 | The app writes into a document something nobody asked for | Review compares versions and leaves no marks. "Last looked at" is kept in the app's data. An anchor is added only when a person asks for a link to that spot | Not built yet |
| T11 | History is lost or damaged by a crash, or when two copies of a project meet | Every record of history is a file that is written once, named by the hash of its content, and never changed. Two copies merge by adding each other's files. A record is checked against its name when read | Not built yet |
| T12 | The approved text contains a change nobody approved | The approved text is built only from approved operations. A property test mixes edits, outside edits, approvals and rejections and compares | Not built yet |
| T13 | The browser version reaches a file outside the picked folder, or sends a file anywhere | The browser enforces the first. For the second there is no server and no code that opens a connection; a test watches the page's requests | **In part (0.1.0).** A test watches every request of the built page and of its worker, and finds none to anywhere but the place the page was loaded from (`tests/built/calls-nothing-but-itself.test.mjs`). That test loads the page as the harness does. Since 0.1.1 a second one starts it the way a person does, without the harness, and holds what the browser reports and what the server was asked for to the same exact list of six files: the page, its script, its style sheet, the worker's script, the core as WebAssembly, and the page's icon (`tests/built/starts-normally.test.mjs`). No folder can be picked yet |

## How the proof for T7 is put together

The system's web view on macOS does not list what a page loaded from the app's own files, so "the
app loaded nothing from elsewhere" is shown in three parts: the page lives at the app's own
address; in a normal run its content security policy had nothing to refuse; and a second run shows
that the policy does refuse an inline script and a connection to another origin.

All three parts are of the debug build of the app, started by the harness: the app can report
what its page loaded only through the harness. A start by a person is not observed, and neither
is the release build, which cannot report at all. The release build is the same program and the
same page without the code that reports; it is checked by what it does not hold.

For the native side, two things are checked, and they are less than "it can open no connection":
none of the network clients that layer rule 4 names is among the crates the app is linked from on
the system it is built on, and the shell's own source names no network interface of the standard
library. A crate outside that list that opens a connection by itself would pass both.

## What a build says about the machine it was built on

No folder of it. The compiler writes the place of an error message into a program, and for a
dependency that place starts with the builder's home folder, which holds the name of the account.
Both builds that ship, the desktop app and the core as WebAssembly, are therefore compiled with
stand-ins for the home folder, cargo's folder and the repository's folder (`/home`, `/cargo`,
`/handbuck`; `xtask/src/building.rs`). A test reads every file of the built app and of the built
page and fails on either folder (`tests/built/names-no-folder-of-the-builder.test.mjs`, since
0.1.1; the builds of 0.1.0 carried the home folder).

## What is not protected

- **Other tools on the machine see unapproved text.** With approvals on, an outside edit stays in
  the file until it is approved or rejected.
- **Without a server, an approval can be faked** by a tool that rewrites the hidden project folder.
- **A person who deletes the hidden project folder** loses the history. The documents are unharmed.
- **A person or tool that edits a file while the app shows a conflict for it.**
- **Documents on disk are not encrypted.**
- **Flaws in the system's web view, in the parser or in the sanitiser.**
- **What a remote image's server learns,** once the person allows remote images for a project.
- **Known flaws in dependencies are not checked for** (0.1.0). The licence check reads the lock
  files; nothing compares them with a list of known flaws
  ([decision 0002](adr/0002-licences-are-checked-by-the-xtask.md)).
- **The check for network clients covers the system the app is built on** (0.1.0). On Windows and
  Linux, Tauri itself brings in an HTTP client. Whether it can be left out there is for the phase
  that builds those systems.
- **A dependency that reads files or opens a connection by itself** (0.1.1). The layer rules read
  the source of the core and of the shell, and compare the app's crates with a list of named
  network clients. A crate outside that list that does either by itself passes them. Dependencies
  are few and are read when one is added.
- **A document that takes long to parse is not interrupted** (0.1.2). The limits are on size and
  on nesting. Within them the parser is given the whole text and no clock stops it. What was
  tried is in `crates/handbuck-core/tests/hostile.rs`; a text that is slow in a way nobody tried
  would make the core busy until it is done.
- **Two different blocks with the same fingerprint** (0.1.2). Between two parses a block is held
  as 128 bits and not as its text. Should two blocks ever share them, the page would go on
  showing the older one. No byte of a document depends on it.
- **The properties of the model are tested on the native core** (0.1.2). The WebAssembly core
  runs the same source and passes the same edit cases, in Chrome; the property tests, the corpus
  and the hostile documents are not run on it.
- **The release build is not observed while it runs** (0.1.1). It holds no code that reports, so
  the `Bridge` contract, the policy probe and the benchmarks run on the debug build only. The
  release build is checked by what it does not hold and by a start of its page; that its app
  behaves as the debug build's does rests on the two being the same program apart from that code.
