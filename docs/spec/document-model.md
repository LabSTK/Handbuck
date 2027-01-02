# The document model

What a document is in memory, and how it changes. This is the truth about what is built in
`crates/handbuck-core/src/document/`. All of it is pure: no file, no window, no clock. New keys
are handed in.

Three sentences hold the model:

1. **A document is its text**, byte for byte as it was read. It is never a tree that is written
   back.
2. **Parsing gives blocks** that know where they sit in that text.
3. **Every change is an operation**: replace this range of the text with this text.

## The text

A document holds its text once, as UTF-8 in one string
([decision 0003](../adr/0003-the-text-of-a-document-is-one-string.md)). Nothing is normalised:
line endings, a byte-order mark and the ending of the last line stay as they were found.

A document is made from bytes. Three things are checked first, in this order:

| Check | If it fails |
|---|---|
| The bytes are at most 50 MB (52,428,800 bytes) | `document_too_large`, with the size and the limit |
| The bytes are valid UTF-8 | `not_a_text_document` |
| No byte is NUL | `not_a_text_document` |

Zero bytes are a document with nothing in it. A file of one line of 50 MB is a document.

### What was found in the text

Asked of a document at any time, and read from its text as it is then:

| Fact | Values |
|---|---|
| The line ending in use | `lf` (`\n`), `crlf` (`\r\n`) or `cr` (`\r` alone): the one that ends the most lines. Among those that tie, and with no line ending at all, the first of `lf`, `crlf`, `cr` |
| Mixed endings | Whether more than one kind ends a line |
| A byte-order mark | Whether the text starts with U+FEFF |
| The last line ends | Whether the text ends with a line ending. A document with nothing in it has no last line, and the answer is no |

## Positions

Inside the core a position is a **byte offset** into the text, and a range is two of them: the
first byte in it and the first byte after it.

**Across the `Bridge`, and in every case file, a position is counted in UTF-16 code units** of the
text as it is, which is how a page counts a string. The core converts. An emoji is four bytes and
two units, so a mistake shows at once. `\r\n` is two units: a part of the page that counts a line
ending as one has to map its positions before it sends them.

| Form | What it is |
|---|---|
| Bytes | An offset into the UTF-8 text. Used only inside the core |
| Units | An offset in UTF-16 code units from the start of the text |
| Line and column | A line, counted from 0, and a column in UTF-16 code units from the start of that line, counted from 0 |

A line ends with `\n`, `\r\n` or a `\r` that no `\n` follows. The line ending belongs to the line
it ends. **The columns of a line run from 0 to one less than the units of the line with its
ending.** The last line has no ending, may be empty, and its columns run from 0 to its length, so
the end of the text is a position. Every position in units is therefore exactly one line and
column: the position just after a line ending is column 0 of the next line, and the position
between `\r` and `\n` is a column of the line they end.

A byte-order mark is one unit and three bytes at position 0, like any other character.

A conversion fails with a code and never guesses:

| Code | When |
|---|---|
| `position_out_of_range` | The position is past the end of the text; the line does not exist; the column is not one of its line |
| `position_inside_a_character` | A byte offset that is not at the start of a character, or a unit offset between the two units of one character |

## Blocks

Parsing the text gives a tree of blocks. The parser is `pulldown-cmark`, set as the Markdown
profile says ([markdown-profile.md](markdown-profile.md), "How the parser is set"), so that the
blocks are those of the profile. A byte-order mark is not given to the parser. Neither is
frontmatter: the core finds it by the profile's rule, only at the very top of a document, and
the parser reads what follows it.

### The kinds

| Kind | What it is | Holds blocks |
|---|---|---|
| `paragraph` | A paragraph | No |
| `heading` | A heading, with its level from 1 to 6. Both the `#` form and the underlined form | No |
| `quote` | A quote, which is also what a callout is | Yes |
| `code` | A code block: fenced, or indented | No |
| `html` | A block of raw HTML | No |
| `list` | A list, bulleted or numbered | `list_item` |
| `list_item` | One item of a list | Yes |
| `table` | A table | `table_head`, `table_row` |
| `table_head`, `table_row` | The first line of a table; a later line. The line of dashes between them is in neither | `table_cell` |
| `table_cell` | One cell | No |
| `rule` | A horizontal rule | No |
| `frontmatter` | The settings between `---` lines at the very top. Always a top-level block, and the first | No |
| `footnote_definition` | `[^name]: …` | Yes |
| `link_definition` | `[name]: address`, where it is the definition the parser uses for that name | No |
| `source` | Text the parser gave no block for. It is shown as its source | No |
| `too_deep` | What lies deeper than the nesting limit (below). It is shown as its source and carries the code `nesting_too_deep` | No |

Text inside a block (emphasis, links, code spans) is not a block. The profile's specification says
how a block is shown.

### What a range covers

A line is **blank** when it holds nothing but spaces and tabs. A byte-order mark is never part of
a line for this purpose, and never part of a block: the first line starts after it.

**A top-level block covers whole lines:** from the first byte of its first line to the last byte
of its last line that is not blank, with that line's ending when it has one. Indentation before
the block is inside its range. Blank lines after it are not.

**A gap is what lies before the first top-level block, between two of them, and after the last.**
There is always one more gap than there are top-level blocks, and a gap may be empty. A gap holds
blank lines and nothing else, except that the first gap starts with the byte-order mark when
there is one. A text with no block is one gap.

**The top-level blocks and the gaps cover the whole text**, in order, without overlap: put
together they are the text's bytes again. This holds for every text. Where the parser gives no
block for lines that are not blank, each run of such lines that follow each other is one `source`
block. A second definition of a name that is already defined is such a line: the parser ignores
it.

**A block inside another** has the range the parser reports for it, cut at its parent's edges and
at the end of the block before it. Blocks inside a parent do not cover the parent: the markers of
a list, the `>` of a quote and the bars of a table lie between them. What is known about these
ranges:

- They do not promise whole lines. A list item starts at its marker. A paragraph inside it starts
  at its first letter. A cell is the text between two bars, with its spaces.
- A paragraph inside a quote or a list that runs over several lines holds the `>` and the
  indentation of its later lines.
- The range of a list, of a list item and of a footnote definition inside another block may end
  with blank lines that follow it, as far as its parent reaches.
- A fenced code block inside another block ends at its last fence, before its line ending.

A top-level block has none of these exceptions, because its range is set by the rule above and
not by the parser. The rule has one cost: blank lines at the end of a code block or an HTML block
that nothing closes before the end of the text are in the gap after it, not in the block.

The place of a block inside a top-level block is the list of its indexes on the way down: `[1, 0]`
is the first block inside the second block inside the top-level block.

### Link definitions and footnotes

A link definition at the top level is a block of its own, one for each definition, also where
several stand on lines that follow each other. A definition inside a quote or a list is part of
that block's source and is no block.

A link definition and a footnote change how other blocks look. Each top-level block therefore
knows **what it depends on** beyond its own bytes. It takes that from the parser, which is what
decides how the block is shown:

- for every link or image in it that is written as a reference (`[text][name]`, `[name][]`,
  `[name]`) and that the parser resolved: the address and the title it resolved to. An empty
  title is no title;
- for every footnote reference in it that the parser reports: the number of that footnote;
- for a footnote definition: the number of its footnote, or that nothing refers to it.

**The core never looks a name up a second time.** Which definition a name stands for is the
parser's answer alone. The parser compares names by Unicode case folding, so that `ẞ` and `SS`
are one name; it counts a run of spaces, tabs and line endings as one space, and no other
character as a space; and it reads a `\` before a bracket in a name. A second comparison written
here would differ from it somewhere, and a block would then stay as it was shown although its
link changed.

A reference with no definition is no link and no footnote for the parser. It is text, and it adds
nothing to what its block depends on. When its definition appears, the parser reports a link or
a footnote in that block, and the block is another. `[^name]` inside code is code, and depends on
nothing.

**A footnote's number** is its place in the order in which the footnotes are first referred to,
where a reference is what the parser reports as one, and it reports one only where a definition
exists. The name at the start of a definition is not a reference. To tell whether two references
name one footnote, the core folds their names as the parser does, with the crate the parser uses
for it (`unicase`). What lies inside a `too_deep` block is shown as its source: its links and
footnotes are not counted.

The names of headings also belong to the whole document: a heading put above another with the
same text changes the lower one's name. The profile's specification says how a name is made
([markdown-profile.md](markdown-profile.md), "The names of headings"). A top-level block
depends on the name of every heading in it, so parsing gives the headings of the document, at
any depth, each with its level, what it reads as, its name and its place. A heading inside a
`too_deep` block is shown as source and has no name.

### Nesting

A top-level block is at level 1; a block inside it at level 2, and so on. Every kind counts: a
list is one level and its item the next, so fifty lists inside each other reach level 100. **The
limit is 100 levels.** A block that would be at level 101 is not parsed further: it becomes one
`too_deep` block that covers its whole range. The document opens all the same, and everything
outside that block is as it would be without the limit.

## Operations

A **replacement** is: this range of the text, and the text that takes its place. An **operation**
is a replacement with who made it and which revision of the document it was made against.

| Part | Inside the core | Across the `Bridge` and in case files |
|---|---|---|
| The range | Two byte offsets | `start` and `end`, in UTF-16 code units |
| The text | UTF-8 | `text` |
| The author | `you` or `outside` | `author`: `"you"` or `"outside"`. Other values are kept for named people and agents, and are refused today with `author_unknown` |
| The revision | A number | `revision` |

- **A range may cover several blocks, or parts of them**, and gaps. Nothing in the model assumes
  that an operation stays inside one block.
- An empty range inserts. An empty text deletes. Both empty is an operation that changes nothing
  and still makes a revision.
- **A document changes through two paths, and through nothing else.** One function applies an
  operation: it replaces one range. A second applies the replacements of a difference together
  (below). It writes the new text in one pass, so that a write from outside that changed every
  line costs one copy of the text and not one copy for each line. What it gives is, by a test on
  any text, what the first function gives for the same replacements one by one.
- **Applying changes the bytes of the range and no other byte.**
- **The document keeps no author.** It applies a replacement and remembers where. Who made a
  change is carried by the operation for whoever records history, which a later phase builds.
- **Applying gives back the inverse**: the replacement that undoes it in the text as it is right
  after. The inverse has no author. Whoever applies it later says who they are, and makes it an
  operation against the revision that applying produced.

An operation is refused, and the document is unchanged, for the first of these that holds:

| # | Code | When |
|---|---|---|
| 1 | `author_unknown` | Across the `Bridge`: the author is not one of the two |
| 2 | `revision_unknown` | The operation names a revision the document has not reached |
| 3 | `revision_too_old` | More than 1,024 operations were applied since that revision |
| 4 | `position_out_of_range` | The range ends before it starts, or it ends past 52,428,800. No text is longer than that, in bytes or in units, so no revision of any document holds such a position |
| 5 | `operation_overlaps_a_later_change` | See revisions |
| 6 | `position_out_of_range` | The range ends past the end of the text |
| 7 | `position_inside_a_character` | The range starts or ends inside a character |
| 8 | `operation_text_is_not_text` | The text holds a NUL |
| 9 | `document_too_large` | The document would be larger than 50 MB afterwards |

Row 4 stands before the operation is moved (revisions, below), so nothing is ever moved that
could become a number the core cannot hold: a position that no text can hold is refused there,
and is never applied somewhere else.

An operation across the `Bridge` whose text is not valid Unicode is not an operation: the request
that carries it cannot be read at all. The same holds for a `start`, an `end` or a `revision`
that is not a whole number from 0 to 2^64 − 1. Every number in that range is read, and judged by
the table above, alike by both builds of the core, although the WebAssembly core counts in
numbers of 32 bits.

## Revisions

A document made from bytes is at revision 0. Every operation that is applied adds one.

An operation is made against a revision. When the document has moved on since, the operation is
not applied blindly: **it is moved over each operation that was applied in between**, in order,
and then applied. For one operation `B` that was applied in between and replaced the range from
`s` to `e` with `n` bytes, the first row that holds is taken:

| # | Where the operation's range lies | What happens to it |
|---|---|---|
| 1 | `B` changed nothing: its range and its text were empty | It stays where it is |
| 2 | It is an insertion at `s`, and `B` was an insertion at `s` too | It is shifted by `n`, to after `B`'s text: what came first stays first |
| 3 | It ends at or before `s` | It stays where it is |
| 4 | It starts at or after `e` | It is shifted by `n − (e − s)` |
| 5 | Anything else: the two ranges share a byte, or one is an insertion strictly inside the other's range | Refused with `operation_overlaps_a_later_change` |

**Moving one replacement over one applied operation is a function of its own**, and the document
uses it. It never wraps: handed a range or an applied operation whose sum is a number the core
cannot hold, which the document never hands it, it answers `position_out_of_range`. The document
remembers the last 1,024 operations for late arrivals, as their positions
and lengths only, not their text, in bytes and in UTF-16 code units. Whoever keeps a replacement
for longer than that, an inverse for undo above all, keeps it current with the same function as
each later operation is applied, and then applies it against the current revision.

The positions of an operation that comes across the `Bridge` are counted, in units, in the text
of the revision it was made against. That text is gone once the document has moved on. Such an
operation is therefore **moved in units first**, by the same table with `s`, `e` and `n` in
units, and only then converted to bytes, in the current text. Where it is not refused, the result
is the operation it would have been had it been converted in its own revision and moved in
bytes.

## Keys

A top-level block has a **key**: a number that the page, a reading position and a review can hold
on to across a re-parse. Keys are not part of the text and are never written into a document. New
keys are handed in by the caller, so a test decides them. It is the caller's duty that no key is
handed in twice for one document, and that keys stay below 2^53, because they cross the `Bridge`
as numbers. The core does not check either.

Blocks inside a top-level block have no key. They are named by their top-level block's key and
their place inside it.

### Comparing two lists of blocks

After a change the text is parsed again, and the new list of top-level blocks is compared with
the old one. Two top-level blocks are **the same** when their kind is the same, their bytes are
the same, and what they depend on (above) is the same in both documents: each link and image
written as a reference resolved to the same address and title, or to none in both; each footnote
has a definition in both or in neither, and the same number. Each heading in it has the same
name.

Each block of the new list gets one of four answers, and each block of the old list that is not
in the new one a fifth:

| Answer | Meaning | Its key |
|---|---|---|
| `kept` | The same block, in the same order relative to the other kept blocks | The old key |
| `moved` | The same block, at another place among the kept ones | The old key |
| `changed` | Another content at the place of an old block | The old key |
| `added` | A block that was not there | A new key |
| `removed` | An old block that is gone | None any more |

How they are found:

1. Blocks that are the same at the start of both lists are paired and `kept`. Then, of what is
   left of both lists, blocks that are the same at the end are paired and `kept`.
2. In what is left, each new block, in order, is paired with the first old block not yet paired
   that is the same. Of these pairs, the longest set that is in the same order in both lists is
   `kept`; its blocks need not be neighbours. The other pairs are `moved`. Where several sets are
   equally long, which one is taken is not promised, only that the same two lists always give the
   same answer.
3. The start and the end of the lists and every `kept` pair are fences. Between two fences that
   follow each other, the old and the new blocks that are still without a pair are paired in
   order: first with first, second with second. Each pair is `changed`. New blocks left over are
   `added`; old blocks left over are `removed`.

No old block is paired twice, so no key appears twice in the new list. A key survives while the
block's content stays, wherever it goes, or while its place stays, whatever is typed into it.
**A block whose bytes are untouched is `changed` when a link definition or a footnote it depends
on changed.**

The result lists every block of the new list in order, with its answer, its key and its range,
and the keys that were removed. Applied to the old list it gives the new list: `kept` and `moved`
blocks are taken from the old list by key, `changed` and `added` blocks are taken from the new
text, `removed` ones are dropped. The page needs new content for `changed` and `added` blocks
only.

Between two comparisons a block is held as its key and a **fingerprint** of what makes it the
same: 128 bits, made by two hashes that each multiply and mix eight bytes at a time with
fixed constants of their own, over its kind, its bytes and what it depends on.
Nothing in it is random, so both builds of the core
and every run agree: the parser keeps its link definitions in an order that differs from one
parse to the next, and nothing here follows that order. The text is not held a second time. Two different blocks with one
fingerprint would be taken for the same, and the page would go on showing the older one; no byte
of the document is at risk from that.

## The difference between two texts

For a write from outside: the old text and the new text give a list of replacements against the
old text. They are in ascending order, do not overlap or touch, start and end between
characters, and each replaces something or inserts something. **Applied to the old text they
give the new text, byte for byte.** Two equal texts give an empty list.

They are operations by whoever wrote the file, `outside`. **They are applied together**, by
the second of the two paths a document changes through, and the function that does it takes no
author, because the document keeps none. The result is that of applying them **from the last to
the first**, each against the revision the one before it produced, so that none has to be
moved, however many there are: each makes a revision, and each is remembered for late
operations as if it had been applied by itself. A difference that is not in ascending order,
overlaps itself, splits a character, holds a NUL or would pass the limit of size is refused as
a whole, and the document is unchanged.

How the difference is found, which decides where a replacement lands when several places would
do:

1. Both texts are cut into lines, with a line's ending counted as part of it.
2. Lines that are equal at the start of both are matched, then lines that are equal at the end of
   what is left.
3. What is left is a stretch of each text. It is searched: the lines that appear exactly once
   in each of the two stretches and are equal are candidates; the longest set of them that is in
   the same order in both is matched, and the stretches between matched lines are treated by
   steps 2 and 3 again. They are treated in turn: first every stretch that the whole texts
   leave, in the order of the text, then every stretch that those leave, and so on.
4. A stretch with no candidate is one replacement. So is a stretch that may not be searched any
   more. Searching is what costs, so it is counted: each search adds the lines of its stretch,
   in both texts, to a count, and a stretch is searched only while the count, with its own
   lines, stays at or under **16 times the lines of both texts together**.
5. Each replacement is narrowed: first by the bytes it has in common at its start, then by the
   bytes it has in common at the end of what is left, each cut back to a character boundary.

So a new paragraph between two others is found as an insertion just before the later one.

**The work grows with the size of the texts and not with its square.** That holds for two texts
with nothing in common, which are one stretch with no candidate. It also holds for two texts
built so that every search matches a line or two and leaves nearly all of its stretch to be
searched again: there the count of step 4 runs out, and what is not yet searched becomes fewer
and larger replacements. It is a difference that is true, not one that is promised to be the
smallest.

## Merging

For a save that finds the file changed: a **base**, the text the app and the file last agreed on,
and two sides, **inside** (the app's text) and **outside** (the file's text), give one merged
text and a list of conflicts.

The base is seen as its **regions**, in order: its gaps and its top-level blocks in turn,
starting and ending with a gap.

1. The difference from the base to each side is taken **by whole lines**: as the difference
   above without its last step, the narrowing. Each replacement then replaces whole lines of the
   base, or stands between two lines, and what it puts in is whole lines.
2. Each replacement **claims** regions.
   - One that replaces lines claims every region those lines share a byte with, and every region
     between those.
   - One that stands between two lines of a block claims that block.
   - One that stands at the edge of a block or in a gap claims that gap and no block, unless its
     lines would run into a block. Right after a block, with a first line that is not blank, it
     claims that block instead. Right before a block, with a last line that is not blank or has
     no line ending, it claims that block instead. Where both hold it claims both blocks and
     the gap between them.
3. Replacements that claim a region in common belong together, and so does every replacement
   that claims a region in common with one of those. Each such set is a **group**.
4. A group with replacements of one side only is applied.
5. For a group with replacements of both sides, the part of the base from the start of its first
   claimed region to the end of its last is taken twice: once with inside's replacements, once
   with outside's. If the two results are equal, that text is used. If not, it is a **conflict**:
   the merged text gets **outside's** result, and the conflict is reported with the range of
   that result in the merged text, which is empty when outside removed it all, and with inside's
   result as text.

So changes to different blocks both survive; two changes to the same block are a conflict for
that block only, and the merged text keeps the outside change until a person chooses. Two sides
that are equal merge to that text with no conflict. A side that is equal to the base merges to
the other side. A conflict covers every region its group claimed, which is more than one block
when a replacement ran across several.

Where a difference came out coarser because its count ran out (step 4 of the difference), a
replacement covers more lines than changed and claims more regions. Such texts merge with more
conflicts, and with nothing of either side lost.

A new paragraph with a blank line between it and its neighbours claims no block, so it does
not conflict with a change to a neighbour. A line put directly above or below a paragraph
becomes part of that paragraph, so it is a change to it.

**Two insertions into the same gap are a conflict when they differ**, also when each is a new
paragraph of its own: the model does not guess the order of two new blocks.

The range of a conflict is in bytes inside the core. The phase that shows a conflict says how it
crosses the `Bridge`.

## Limits

| Limit | Value | Beyond it | Code |
|---|---|---|---|
| Size of a document | 50 MB | It is not made; an operation that would pass the limit is refused | `document_too_large`, with the size and the limit |
| Nesting | 100 levels | The document opens; what is deeper is one `too_deep` block | `nesting_too_deep`, on that block. The limit is a constant of the core |
| Encoding | UTF-8, without NUL | It is not made | `not_a_text_document` |
| Operations remembered for moving | 1,024 | An older operation is refused | `revision_too_old` |
| Searching for a difference | 16 times the lines of both texts | What is not yet searched is one replacement for each stretch | None: the difference is still true. The limit is a constant of the core |

The code is for the interface, which turns it into a sentence from the catalogue of messages and
names the file. The core never writes a sentence, and no code carries any content of a document.

## Edit cases

A conformance case of the kind `edit` ([conformance.md](conformance.md)) holds a document and
operations in the form they have across the `Bridge`:

```json
{
  "document": "one 🦌\r\ntwo\r\n",
  "operations": [{ "start": 4, "end": 6, "text": "deer", "author": "you", "revision": 0 }]
}
```

The result is the document's bytes after every operation was applied in order. When an operation
is refused, the result is instead the text `refused N CODE`, with the number of that operation
counted from 0 and its code. When the document cannot be made, the result is `refused document
CODE`. An input that is not of this form gives `bad_case`.
