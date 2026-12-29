# 0003 — The text of a document is one string

**Date:** 2026-12-29
**Status:** accepted
**Decided by:** the session that built the document model

## The question

The document model holds a document's text and changes it only by replacing a range. The design
asks for two things of the structure that holds it: the text is never held twice, and an edit in
the middle of a large file is cheap. The usual answer to the second is a rope, a tree of small
pieces of text, in which an edit touches one piece.

Example with real values: the generated document of 20,004 lines is 2 MB. One character typed in
its middle is one operation, after which the document is parsed again.

## The options

1. **A rope.** An edit in the middle costs microseconds whatever the size. But the parser,
   `pulldown-cmark`, reads one unbroken piece of text. Every parse would first copy the rope
   into such a piece: 2 MB copied for every keystroke, and the text held twice while it is
   parsed. The stable release of the usual library for it is also a dependency of its own.
2. **One string.** An edit in the middle moves the bytes after it: on average half the text. The
   parser reads the string as it is, with no copy. Nothing is added to the app or to the page.

## The decision

Option 2. Measured on the Apple M2 Pro, in the build the desktop app ships: the operation alone,
in the middle of the document of 20,004 lines, takes 0.3 ms, of which most is counting the
UTF-16 code units before it and the rest is moving one megabyte. Parsing that document again
takes 7.5 ms. The edit is a twenty-fifth of what follows it, so a rope would save a third of a
millisecond and cost a copy of the text for each parse.

At the limit of size, 50 MB, an edit at the start moves 50 MB: about ten milliseconds. Parsing
such a document takes far longer than that, so the string is not what limits it.

## What follows

- `Document` holds a `String`. Bytes read from a file become the text without a copy.
- Applying the replacements of a difference writes the new text in one pass, and holds the old
  text until it is done. That is the one moment the text is held twice. A write from outside
  holds it twice anyway: the text the app had, and the text that was read.
- What decides whether typing in a large document is fast is parsing, not the text: see
  `docs/speed.md` for the numbers. If parsing is later done only around an edit, the string still
  serves, because a part of it can be handed to the parser as it is.
- Worth opening again if a document is ever edited without being parsed as a whole, and the
  0.3 ms then show in a measurement.
