# Changelog

Every version of Handbuck, newest first. A `0.x` version promises nothing: a format, a setting or a
command may change between any two of them. The documents themselves are plain Markdown and are
never at risk from that.

## 0.1.4 — 2027-01-02

The Markdown profile and rendering. The core turns the blocks of a document into HTML that is
safe to put on a page. No document is opened yet, and no window shows one.

- **The profile is specified** (`docs/spec/markdown-profile.md`): CommonMark with GitHub's
  tables, task lists, strikethrough, footnotes and callouts; frontmatter; `mermaid` blocks;
  `<details>`, `<mark>`, `<sub>`, `<sup>` and `<img width>`; and what is left alone and shown as
  it is written. `docs/guide/the-format.md` says the same for people and agents who write these
  files with other tools.
- **A document's blocks as HTML.** One piece for each top-level block, or for a run of blocks
  that belong together, as a `<details>` opened in one block and closed in a later one. The
  pieces can be asked for some blocks only. The same text gives the same HTML each time, in both
  builds of the core.
- **Raw HTML is shown through a fixed list of tags and attributes**, by a reader of tags of the
  core's own and no library (`docs/adr/0005-raw-html-is-read-by-the-core-itself.md`). A tag off
  the list is shown as text. A tag left open is closed where its paragraph or block ends. An
  HTML comment is shown as a note.
- **An address is checked before it becomes a link or an image**: `http`, `https` and `mailto`
  for a link, `http` and `https` for an image, and anything relative. Everything else,
  `javascript:` and `data:` among them, is shown as text.
- **No image loads by itself.** The HTML of an image holds no `src`: a local image is a path for
  the interface to load, a remote one is marked and waits.
- **Frontmatter is only at the very top of a document.** The same lines further down are a rule
  and a heading, as in CommonMark; the model of 0.1.3 took them for frontmatter too. Its
  settings are read by the core itself, for `name: value` and simple lists; anything else in it
  is shown as its source.
- **Headings have names**, by GitHub's rule, so that `report.md#budget` leads to the same place
  here and there. A heading whose name changes because of a heading above it is reported as
  changed. The outline lists the headings and the spots made with `<a id="…">`.
- **Math is shown as it is typed.** In 0.1.3 the parser read the stars and underscores between
  two dollar signs as emphasis. `[[Page]]` is a link.
- Rendering cases are a kind of conformance case (`docs/spec/conformance.md`): thirty, written
  by hand, that both builds of the core pass. Sixty known ways to smuggle script into HTML and
  thousands of pieces of generated HTML soup are held to the list by an HTML reader that is not
  our own, in the tests only.
- The generated corpus has a ninth variant, `readme`, with the habits of real READMEs written
  into it. No test document and no expected result comes from the web
  (`docs/adr/0006-the-rendering-cases-are-our-own.md`).
- **The page downloads 160 KB before everything is on screen, 105 KB more than in 0.1.3**: the
  Markdown parser is in the page's core now. A first visit on a line of 20 Mbps takes about
  200 ms where it took 146 ms; the owner accepted that number. The app is the same size.

## 0.1.3 — 2026-12-30

The fixes from the review of 0.1.2. No document is opened yet.

- An operation that arrives late with a position no text can hold is refused, by both builds of
  the core. In 0.1.2 the core of the browser version put it somewhere else in the text. A
  position across the `Bridge` is a whole number of 64 bits for both builds, and one past
  52,428,800 is refused before anything is computed with it (`docs/spec/document-model.md`).
- The difference between two texts takes time that grows with their size, also for texts built
  to be compared slowly: its search is held to sixteen times the lines of both texts, and what is
  not searched becomes fewer and larger replacements. A pair of 48,000 lines that took 23.6 s
  takes 0.1 s.
- A block follows its links and footnotes by what the parser made of them, and no longer by a
  second comparison of their names. A paragraph with `[ẞ]` is reported as changed when the
  definition of `SS` changes; the name of a footnote may hold a space; `[^name]` inside code
  depends on nothing. Parsing got about a twentieth faster by it.
- A rule at nesting level 101 is too deep, like any other block.
- A keystroke as the page sends it, with its position in UTF-16 code units, is converted from
  where the last one ended and no longer from a table of the whole document. In the document of
  20,004 lines it took 1.5 ms longer than a keystroke in bytes, and now takes the same. The
  benchmarks measure it under a name of its own, `core.keystroke.*`.
- The benchmarks no longer fail for a difference that is rounding or the luck of one start: the
  measures of the core keep three digits and are taken in five starts, and the noise is never
  taken as less than one step of the rounding (`benchmarks/README.md`).
- The desktop app and the page check the core's arithmetic, as the tests always did: a sum that
  does not fit its number stops the core and never becomes another place in a text. In a browser
  the page then says that the core did not answer; before, a core that stopped left its request
  waiting for ever (`docs/adr/0004-the-core-checks-its-arithmetic-in-the-builds-that-ship.md`).
- A step of the page that waits for a frame of the screen may land one frame later without
  failing the benchmarks. `slow-check` failed on that twice although the page had not changed.
- The function that applies a difference takes no author: the document keeps none.
- Seven faults that passed every fast test now each fail one. The fuzz runs send operations as a
  caller may send them, right or wrong, late or not, and try new texts in every `slow-check`,
  which prints the seed to repeat them with.
- The core names `unicase` 2.10.0 as a dependency of its own. It is the crate the parser folds
  names with and was already among the app's crates.

## 0.1.2 — 2026-12-29

The document model, inside the core. No document is opened yet: there is still nothing new to see
in the window.

- A document is its text, byte for byte: line endings, a byte-order mark and the ending of the last
  line are never changed. An empty file is a document. More than 50 MB, text that is not UTF-8, and
  text with a NUL in it are not (`docs/spec/document-model.md`).
- The text is parsed into blocks that know where they sit in it. The top-level blocks and the gaps
  between them are the text again, for every text. What is nested deeper than 100 levels is shown
  as its source and the document opens all the same.
- Every change is an operation: replace this range with this text. An operation may run across
  several blocks. It can be undone, and one that arrives late is moved over what was applied in
  between, or refused.
- Positions are converted between bytes, UTF-16 code units, and line with column.
- Two lists of blocks are compared, with a key for each block that survives while its content or
  its place stays. A block is reported as changed when a link definition or a footnote it uses
  changed.
- The difference between two texts, as replacements, and a three-way merge with a conflict for the
  blocks that both sides changed. The merged text keeps the outside change.
- Conformance cases of the kind `edit`, which the native core and the WebAssembly core both pass.
- The corpus has eight variants of every generated document: Windows and mixed line endings, a
  byte-order mark, no ending on the last line, tabs, emoji, footnotes, link definitions.
- The benchmarks time the core by itself: parsing, and a keystroke followed by parsing again and
  comparing (`docs/speed.md`).
- New dependency of the core: `pulldown-cmark` 0.13.6, the Markdown parser.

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
