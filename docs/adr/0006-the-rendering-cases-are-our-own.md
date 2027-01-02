# 0006 — The rendering cases are our own

**Date:** 2027-01-02
**Status:** accepted
**Decided by:** the owner

## The question

The design put the examples of the CommonMark and GitHub specifications into the repository as
rendering cases, with a list of those the profile does not agree with. Each example is a piece of
Markdown and the HTML it must give: `*foo*` and `<p><em>foo</em></p>`. Both specifications are
under CC BY-SA 4.0, which is not the licence of this repository and not on the list of licences
its check allows.

## The options

1. **Their examples in the repository.** Someone else wrote the expected HTML, which is their
   worth. But Handbuck's HTML differs from theirs on purpose: a heading carries its name, a code
   block its language in another form, an image no `src`, and a tag that is not allowed is shown
   as text. Every example with one of these would be on the list of differences and prove
   nothing. And files under another licence would sit in the repository.
2. **Their examples fetched on demand,** compared by a slow test. Nothing foreign in the
   repository. A download, a cache and the same list to keep.
3. **Cases written for Handbuck, by hand.** At least one for every row of the profile's
   specification. Nothing under another licence. No outside check of how the core turns what the
   parser reports into HTML.

## The decision

Option 3, with a property test for what hand-written cases cannot cover. Whether Markdown is read
as the two specifications say is the parser's to show, and its own tests run their examples; what
is Handbuck's own is the step from there to HTML, which nobody else's examples describe.

## What follows

- `conformance/cases/` holds rendering cases of our own, each saying what it protects.
- A property test over generated Markdown holds that the text a reader sees in the HTML is the
  text the parser reported, in the same order, and that the HTML holds nothing that is not on
  the allowed list.
- `NOTICE` names neither specification, and the corpus holds neither.
- `docs/spec/markdown-profile.md` lists by hand where the profile differs from the two
  specifications.
- Worth opening again if a fault is found that an example of either specification would have
  caught.
