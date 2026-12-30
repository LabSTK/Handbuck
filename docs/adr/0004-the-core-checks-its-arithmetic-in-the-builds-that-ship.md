# 0004 — The core checks its arithmetic in the builds that ship

**Date:** 2026-12-30
**Status:** accepted
**Decided by:** the owner

## The question

The core counts positions in a person's text. A number has a largest value, and a sum that goes
past it can do one of two things: stop the program, or wrap around into a small number and go
on. The test builds stop. The builds that ship, the desktop app and the page, wrapped.

The review of 0.1.2 found what that means. An operation that arrived late with the position
4294967295 was moved by 5. In the core of the page the sum became 4, and an `X` was put at
position 4 of a text where nobody had typed. The native test build stopped on the same sum. That
fault is fixed: such a position is refused before anything is computed with it. The question is
what a fault of the same kind should do if one slips in somewhere else.

## The options

| Option | What a sum that does not fit does | Cost |
|---|---|---|
| Check the core's arithmetic in the builds that ship | The core stops. The desktop app ends; in a browser the page says that the core did not answer. No document is changed | Time: none that shows. Six measures of the core, five starts each, three times with the checks and three times without: every difference inside the noise (a keystroke in 2,007 lines 0.656 against 0.659 ms, in 20,004 lines 7.21 against 7.24 ms). The app: no byte, because it links none of that arithmetic yet. The page: 332 bytes more in its core, and with the worker's lines for a core that stops 224 bytes more to download. An app that ends is itself something that must never happen (T9) |
| Leave it | The sum wraps. What comes of it is not known in advance: a refusal, or an edit in a place nobody chose, which a save then writes | Nothing in time or size. A fault of this kind changes a person's document without a word (T2) |

Checking the arithmetic of every crate, not only the core's, was measured once as well: the two
measures in the document of 20,004 lines read 0.2 to 0.3 ms higher, inside their noise. It was
not taken, for another reason: the parser and the other crates are other people's code, written
and tested without these checks, and a sum that wraps there on purpose would end the app.

## The decision

The core's arithmetic is checked in both builds that ship. A wrong edit that nobody sees is
worse than a stop that everybody sees, and the tests already run with the checks on, so the
builds that ship now behave as the tested ones do.

## What follows

- `Cargo.toml` sets `overflow-checks = true` for `handbuck-core` in the profile of the desktop
  app and in the profile of the page's core. `cargo xtask check` fails when either is missing.
- A test of the built page reads its core for the words it stops with
  (`tests/built/checks-the-cores-arithmetic.test.mjs`). The desktop app cannot be read for them
  yet: its program links none of the core's arithmetic. When it does, that test reads it too.
- A core that stops in a browser must not leave a request waiting for ever. The worker tells the
  page that its core stopped, the `Bridge` rejects that request and every later one with
  `core_stopped`, and the interface says that the core did not answer
  ([bridge.md](../spec/bridge.md)). What a core that stopped still holds is not trusted.
- In the desktop app a stop ends the program. Before a document can be edited there, the phase
  that builds saving has to make sure that an app which ends loses no more than the keystrokes
  since the last save.
- Seen once, with the fault of 0.1.2 put back: the page's core as it is now built stops on the
  case of that fault; with the checks switched off again it answers `1234X5abcdefgh`.
- Worth opening again if a later phase measures a cost that shows, or if a stop turns out to
  cost a person more than the wrong edit it prevents.
