# 0005 — Raw HTML is read by the core itself, not by a sanitiser library

**Date:** 2027-01-02
**Status:** accepted
**Decided by:** the owner

## The question

Raw HTML in a document is shown through a fixed list of allowed tags, and nothing in a document
may run. The design counted the sanitiser among other people's code, which meant a library. How
is `H<sub>2</sub>O <script>alert(1)</script>` made safe on its way to the page?

Two things were decided before and bind the answer. A tag that is not on the list is shown as
text: the eight characters `<script>` appear, and nothing is removed. And the core renders one
block at a time, while a tag may open in one block and close in a later one.

## The options

1. **A sanitiser library.** It reads a whole piece of HTML as a browser would, builds the tree,
   removes what is not allowed and writes the tree out. It is written and attacked by many
   people, and it knows the odd rules by which browsers read HTML. It removes a tag that is not
   allowed, where the profile shows it as text, so a reader of tags of our own is needed beside
   it. It needs a whole piece of HTML, and the parser hands over `<sub>` and `</sub>` as two
   pieces with Markdown between them; given `<sub>` alone it closes it at once. It brings a full
   HTML parser into the page's download. It would also filter the HTML the core writes itself,
   and so could hide a fault of the renderer.
2. **A reader of tags in the core.** A tag from the document is read into its name and its
   attributes, each is looked up in the list, and a new tag is written from what was found, with
   every value escaped. All other text has `<`, `>`, `&` and `"` escaped. Nothing of a document
   is copied into the HTML as it stands. A few hundred lines, no dependency, nothing added to the
   download beyond them. It is security code of our own, read by fewer people.

## The decision

Option 2. Option 1 does not spare the reader of tags, and with option 2 a mistake in reading a
tag shows something oddly and cannot put a tag on the page that is not on the list.

## What follows

- `docs/spec/markdown-profile.md`, "Raw HTML", holds the list and the rules.
- **The judge is not our own code.** The hostile tests and the property test read the core's
  HTML with an HTML parser from a library, which is among the crates of the tests only, and fail
  on any tag, attribute or address that is not on the list.
- The page's content security policy, which forbids inline script, stays the second line behind
  this one.
- The trust list no longer names a sanitiser among other people's code: a flaw in how raw HTML is
  filtered is a flaw of Handbuck.
- Worth opening again if the list grows to tags that change how a browser reads what follows
  them (`svg`, `math`, `style`, `textarea`, `template`). None is on it.
