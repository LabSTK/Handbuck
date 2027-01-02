# The Markdown profile

What a Handbuck document may hold, and how each thing in it is shown. A document is a `.md` file
that every Markdown tool can read; nothing in it needs Handbuck. This page is the description of
the format for a person or an agent who writes such files, and the truth about what
`crates/handbuck-core/src/profile/` builds: one block as HTML that is safe to put on a page.

Three sentences hold the profile:

1. **It is CommonMark with GitHub's additions** and a few conventions that exist elsewhere, each
   of which still reads well as plain text and on GitHub.
2. **What is not in the profile is kept and shown as it is written.** Nothing is dropped and
   nothing is rewritten.
3. **Nothing in a document runs, and nothing in it loads by itself.**

Showing a document never changes it. Everything on this page is about what is shown; the file
stays byte for byte as it was read ([document-model.md](document-model.md)).

## What is in the profile

### Blocks

| What | Written as | Shown as |
|---|---|---|
| Paragraph | Lines of text | A paragraph. A line ending inside it is a space |
| Heading | `# Budget` to `###### Budget`, or a line underlined with `===` or `---` | A heading of level 1 to 6, with its name (below) |
| Quote | `> text` | A quote |
| Callout | A quote whose first line is `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or `[!CAUTION]` and nothing else | A coloured box of that kind. The line with the mark is not shown |
| Bulleted list | `- item`, also `*` and `+` | A list |
| Numbered list | `1. item`, also `1)` | A numbered list that starts at the number of its first item |
| Task item | `- [ ] open`, `- [x] done`, in either kind of list | An item with a box, ticked or not |
| Code block | Three backticks or tildes around it, with a language after the first three: `` ```rust ``. Or every line indented by four spaces | The text as it is, with its language. Colouring is done by the interface |
| Diagram | A fenced block with the language `mermaid` | Marked as a diagram. The interface draws it; until then it is a code block |
| Table | Lines with `\|` between the cells, and a line of dashes under the first. `:--`, `:-:` and `--:` in that line align a column | A table |
| Rule | `---`, `***` or `___` on a line of its own | A horizontal line |
| Frontmatter | Settings between two `---` lines at the very top (below) | A header with each setting and its value |
| Footnote | `[^1]` in the text, and `[^1]: the note` on a line of its own | A number in the text; the note where it is written, with that number |
| Link definition | `[name]: address "Title"` | Not shown (below). Links that use the name go to the address |
| HTML | Tags from the list below | What the tags mean |

### Inside a block

| What | Written as | Shown as |
|---|---|---|
| Emphasis | `*text*` or `_text_` | Italic |
| Strong emphasis | `**text**` or `__text__` | Bold |
| Strikethrough | `~~text~~` or `~text~`, around whole words | Struck through |
| Code | `` `text` `` | Code |
| Link | `[text](address "Title")`, `[text][name]`, `[name]`, `<https://example.org>`, `<ada@example.org>` | A link. The title is its tooltip. The last form writes to that address |
| Link to another document | A relative link: `[the report](../report.md)`, `[the budget](report.md#budget)` | A link that opens that document, at that heading |
| Image | `![description](pic.png "Title")` | The image (below) |
| Line break | A backslash at the end of a line, or two spaces there | A line break |
| Highlight, subscript, superscript | `<mark>text</mark>`, `H<sub>2</sub>O`, `x<sup>2</sup>` | Highlighted, lowered, raised |
| Image with a size | `<img src="pic.png" width="300">` | The image at that width |
| Collapsible section | `<details>`, `<summary>Title</summary>`, Markdown after a blank line, `</details>` | A section that opens and closes |
| A spot to link to | `<a id="spot"></a>` | Nothing. `report.md#spot` leads there |
| Characters by name | `&copy;`, `&#169;` | The character |

A backslash before a character of punctuation makes it an ordinary character: `\*` is a star.

## What is left alone

| Found in a file | Shown as |
|---|---|
| `$x^2$` and `$$…$$` | The same characters, dollar signs included, as text. Stars and underscores between the dollar signs are not read as emphasis |
| `[[Page]]`, `[[Page\|shown text]]` | A link to the document of that name. The file keeps the double brackets |
| `![[Page]]` | The same characters, as text: one document is not shown inside another |
| A fenced block in a language Handbuck has no use for | A plain code block with that language |
| CriticMarkup: `{++new++}`, `{--old--}`, `{~~old~>new~~}`, `{>>note<<}`, `{==text==}` | Its braces and marks as text. What stands between them is ordinary Markdown |
| A web address with no brackets: `www.example.org`, `https://example.org` | Text. Between `<` and `>` it is a link |
| `==text==`, `H~2~O`, `x^2^`, `:::` containers, `{#id .class}` | The same characters, as text |
| An HTML tag that is not on the list | The tag as text: `<script>` shows as the eight characters it is |
| An address of a kind that is not allowed | The link or the tag as it is written, as text |
| A second definition of a name that is already defined | Its source |
| What lies deeper than 100 levels of nesting | Its source, with the code `nesting_too_deep` |
| Anything else the parser gives no block for | Its source |

"Its source" is the text of that block exactly as it stands in the file, in a fixed-width face.

### HTML comments

`<!-- … -->` is how a person or a tool leaves a note in a file that is not part of its text.
The rendered view shows it, and shows it as what it is: a note set apart from the text, never
as a sentence of the document (the owner, 2027-01-02). The core hands over the words between
`<!--` and `-->` as text, marked as an HTML comment; how the note looks is the interface's.

It is called an HTML comment everywhere, and never a comment alone: comments are what people
write about a document, which are kept beside it and not in it.

### What the rendered view does not show

Two things in a file are understood and have nothing to look at. They stay in the file and are
there in the source editor.

| What | Why it is not shown |
|---|---|
| A link definition, `[name]: address` | It is the second half of a link, and the link shows it |
| An attribute that is not on the list, on a tag that is: `class`, `style`, `onclick` | The tag is shown without it |

## Frontmatter

A document starts with frontmatter when **its first line is `---`** and a later line is `---` or
`...`, with at least one line between them. Spaces after the dashes are allowed. A byte-order
mark before the first line does not count as part of it. A blank line above the first `---`
means there is no frontmatter: the `---` is then a rule.

Only the top of a document can hold frontmatter. The same lines further down are what CommonMark
says they are: a rule, and a heading underlined with `---`.

The header shows what Handbuck can read of the settings, which is this much of YAML,
read by the core itself and by no library:

| Line | Read as |
|---|---|
| `name: value` | A setting. The value is the rest of the line; quotes around all of it, `"…"` or `'…'`, are taken off |
| `name: [one, two]` | A setting with a list of values |
| `name:` followed by lines of `- value` | The same list |
| A blank line, or a line that starts with `#` | Nothing |

Every value is shown as the text it is written as: `true`, `2026-12-31` and `3` are not turned
into anything. A name appears once. **Frontmatter with any other line in it is shown as its
source**, with no error: a setting inside a setting, a value over several lines, text that is not
YAML at all.

## The names of headings

A heading has a name, so that `report.md#budget` leads to it here and on GitHub. The name is made
from the heading's text: what it reads as, with the text of links and of code in it, without its
marks and without images. A line ending inside a heading is a space.

1. Every letter becomes lower-case.
2. Every character is dropped that is not a letter, a digit, `-`, `_` or a space.
3. Every space becomes `-`.
4. A name that an earlier heading of the document already has gets `-1` at its end, the next one
   `-2`, and so on, until it is a name no earlier heading has.

So `## Budget & Plan` is `budget--plan`, and a second `## Budget` is `budget-1`. "Letter" and
"digit" are Unicode's alphabetic and numeric characters, so `## Übersicht` is `übersicht`. A
heading with no such character has the empty name.

A spot made with `<a id="spot"></a>` has the name written in it, exactly. Where a heading and a
spot share a name, the link leads to whichever comes first.

A name belongs to the whole document: a heading put above another with the same text changes the
lower one's name. The comparison of two lists of blocks knows that
([document-model.md](document-model.md), "Comparing two lists of blocks").

## Footnotes

A footnote's number is its place in the order in which the footnotes are first referred to. The
note is shown where it is written, not moved to the end of the document, with its number in front
of it. A note that nothing refers to is shown with the name it was given. `[^name]` with no note
is text.

No link back from a note to its references is written into the HTML. The interface finds them by
the number.

## Links and addresses

An address is checked before it becomes a link or an image, in the form the parser hands it over:
with `&colon;` and `&#58;` already turned into the characters they stand for. Spaces around an
address are not part of it.

| The address | Is |
|---|---|
| Holds a control character (a tab, a line ending, NUL to U+001F, U+007F) | Not allowed |
| Starts with two of `/` and `\`, in any mix | Not allowed |
| Starts with letters, digits, `+`, `.` or `-` and then `:` | Allowed when what stands before the `:` is on the list for its use, in any mix of capitals. Otherwise not allowed |
| Anything else | A relative address: a path, a `#name`, or both |

| Use | Allowed before the `:` |
|---|---|
| A link | `http`, `https`, `mailto` |
| An image | `http`, `https` |

So `[x](javascript:alert(1))`, `[x](JaVaScRiPt:alert(1))`, `[x](&#106;avascript:alert(1))`,
`[x](data:text/html,…)`, `[x](file:///etc/passwd)` and `[x](//example.org)` are each shown as the
characters they are written with, and none is a link.

A relative address is meant from the folder of the document. One that starts with a single `/`
is meant from the top of the project. The core does not look whether the file exists; whoever
opens the link does.

**A link opens nothing by itself.** The interface opens a document of the project in the app,
and anything else in the system's browser, on a click, with the address shown first.

## Images

| The address | What the core hands over |
|---|---|
| Relative | The path, marked local. The interface loads the file through the project's files |
| `http` or `https` | The address, marked remote. **Nothing is fetched** until the person allows remote images for the project |
| Not allowed | The image as it is written, as text |

The HTML of an image never holds an address the page would load by itself. That is true of
`![…](…)` and of `<img src="…">` alike.

An image's description is what is read out and what shows when the image cannot. Its title is
shown by a setting of the person's, which is handed to the core:

| Setting | An image with a title |
|---|---|
| Tooltip (the default) | Shows the title when pointed at |
| Caption | An image that stands alone in its paragraph shows the title under it. Any other image shows it when pointed at |

`width` and `height` of an `<img>` are kept when they are digits, or digits and `%`.

## Raw HTML

Raw HTML is kept in the file and shown through a fixed list. The list starts from the one GitHub
shows Markdown through, with fewer attributes.

**Allowed tags:** `a`, `abbr`, `b`, `bdo`, `blockquote`, `br`, `caption`, `cite`, `code`, `dd`,
`del`, `details`, `dfn`, `div`, `dl`, `dt`, `em`, `figcaption`, `figure`, `h1` to `h6`, `hr`,
`i`, `img`, `ins`, `kbd`, `li`, `mark`, `ol`, `p`, `pre`, `q`, `rp`, `rt`, `ruby`, `s`, `samp`,
`small`, `span`, `strike`, `strong`, `sub`, `summary`, `sup`, `table`, `tbody`, `td`, `tfoot`,
`th`, `thead`, `time`, `tr`, `tt`, `u`, `ul`, `var`, `wbr`.

`u` is the one tag here that GitHub's list does not have: underline is not in the profile, and a
tag already in a file is still displayed.

**Allowed attributes:**

| On | Attributes |
|---|---|
| Every allowed tag | `title`, `lang`, `dir` (`ltr`, `rtl` or `auto`), `align` (`left`, `center`, `right` or `justify`) |
| `a` | `href`, checked as the address of a link; `id`, which makes a spot to link to |
| `img` | `src`, checked as the address of an image; `alt`, `width`, `height` |
| `td`, `th` | `colspan`, `rowspan` (digits), `valign` (`top`, `middle`, `bottom` or `baseline`) |
| `ol` | `start` (digits) |
| `details` | `open` |
| `time` | `datetime` |

The rules:

- **A tag that is not on the list is shown as text**, the opening tag and the closing tag each
  where it stands, and what is between them is shown as what it is. `<script>alert(1)</script>`
  shows those characters and runs nothing.
- **An attribute that is not on the list, or whose value is not of the form the table gives, is
  left out** of what is shown. So is every attribute whose name starts with `on`, every `style`,
  every `class` and every `id` but the one on `a`.
- **A tag whose address is not allowed is shown as text**, whole: `<a href="javascript:…">`.
- Names of tags and attributes are read in any mix of capitals.
- An HTML comment is shown as a note (above). `<?…?>`, `<!DOCTYPE …>` and `<![CDATA[…]]>` are
  shown as text.
- **A tag that is opened and not closed is closed** at the end of the Markdown it was opened in:
  the paragraph, the list item, the quote, and at the latest the end of its block. A closing tag
  with nothing open to close is shown as text. What is shown is therefore always whole, and a
  `<b>` someone forgot to close cannot make the rest of a document bold.
- Text inside a block of HTML is shown as text. Markdown is not read there, as in CommonMark:
  it is read again after a blank line. A character written by name, `&copy;`, stays as it is
  written and is shown as the character.

**The core writes every tag of its HTML itself.** Nothing of a document is copied into the HTML
as it stands. A tag from the document is read into its name and its attributes, each is looked up
in the list, and a new tag is written from what was found, with every value escaped. All other
text of the document has `<`, `>`, `&` and `"` escaped. A mistake in reading a tag can therefore
show something oddly, and cannot put a tag on the page that is not on the list.
This is a reader of tags of our own and no sanitiser from a library
([decision 0005](../adr/0005-raw-html-is-read-by-the-core-itself.md)).

### Runs of blocks that belong together

A block of HTML may open a tag that a later block of HTML closes, with Markdown between them:

```markdown
<details>
<summary>The numbers</summary>

| Year | Sum |
|---|---|
| 2026 | 12 |

</details>
```

These are three top-level blocks. Shown one by one the table would stand outside the section, so
they are **a run**: shown as one, and moved as one. A run starts at a top-level block of HTML
that leaves an allowed tag open, and ends at the first later top-level block of HTML at whose end
every one of those tags is closed. Every block between them is in it. A run inside a run is part
of the outer one.

A run holds at most **1,000 top-level blocks**; the number is a starting value. Where no block
closes the tag within that, there is no run: the tag is closed at the end of its own block, as
any tag is.

Looking for the end of a run that has none costs up to 1,000 blocks each time, so it is counted.
Once the blocks looked at in vain pass 1,000,000 and 16 for every top-level block of the
document, no further run is looked for, and every later block is shown by itself. Only a
document built of thousands of tags that nobody closes gets there.

## What the core hands to the interface

The core shows nothing. For a document it gives, in the order of the text, one piece of HTML for
each top-level block, or one for a run. The same block in the same document gives the same HTML
each time, in both builds of the core.

| Block | HTML |
|---|---|
| Paragraph | `<p>…</p>` |
| Heading | `<h2 data-name="budget">…</h2>` |
| Quote | `<blockquote>…</blockquote>` |
| Callout | `<blockquote data-callout="note">…</blockquote>`, with `note`, `tip`, `important`, `warning` or `caution`. The word shown with the box is the interface's, from the catalogue of messages |
| Lists | `<ul>`, `<ol>`, `<ol start="3">`, `<li>` |
| Task item | `<li data-task="open" data-task-at="2">` or `data-task="done"`, with a box that cannot be clicked as its first element |
| Code block | `<pre data-language="rust"><code>…</code></pre>`. The language is the first word after the fence, as written. Without one there is no attribute |
| Diagram | `<pre data-diagram="mermaid"><code>…</code></pre>` |
| Table | `<table>` with `<thead>`, `<tbody>`, `<tr>`, `<th>`, `<td>`; `align="right"` on the cells of an aligned column |
| Rule | `<hr>` |
| Frontmatter | `<dl data-frontmatter>` with a `<dt>` for each name and a `<dd>` for each value |
| Footnote | In the text `<sup data-footnote="1">1</sup>`. The note: `<div data-footnote-note="1">…</div>`, or `data-footnote-note=""` when nothing refers to it |
| Link definition | Nothing |
| Shown as its source | `<pre data-source>…</pre>`, and `<pre data-source="nesting_too_deep">` |

| Inside a block | HTML |
|---|---|
| Emphasis, strong emphasis, strikethrough, code | `<em>`, `<strong>`, `<del>`, `<code>` |
| Link | `<a href="…" title="…">` |
| Link written `[[Page]]` | `<a data-wikilink="Page">`, with no address: which document it is, is for whoever knows the project |
| Image | `<img data-local="pic.png" alt="…" title="…">` or `<img data-remote="https://…" …>`, never with `src`. As a caption: `<figure>` with the image and a `<figcaption>` |
| A spot to link to | `<a data-spot="spot"></a>` |
| `$…$`, `$$…$$` | `<span data-math>` and `<span data-math="display">` around the characters as written |
| HTML comment | `<span data-html-comment>` around its words, inside a block; `<div data-html-comment>` where it stands as a block of its own |
| Line break | `<br>` |

**No `id`, no `class`, no `style` and no `src` is ever written.** A name a document chooses can
therefore never take the place of a name the page itself uses.

**The place of a task's box.** `data-task-at` is where the `[` of `[ ]` stands, counted in
UTF-16 code units from the start of the item's top-level block. It is counted from the block and
not from the start of the document, so that a line typed further up does not change this block's
HTML.

**The outline** of a document is the list of its headings in order, each with its level, its
text, its name and its top-level block, and the list of its spots, each with its name and its
top-level block. The core names a block by its place in the document; whoever holds the keys
turns the place into a key.

**Some of a document.** The pieces can be asked for some top-level blocks only, which is how a
view shows what is on screen. A block inside a run brings the whole run. The pieces are then
exactly those the whole document gives for these blocks.

## Limits

| Limit | Value | Beyond it |
|---|---|---|
| A run of blocks | 1,000 top-level blocks | No run: the tag is closed at the end of its block |
| Looking for runs that have no end | 1,000,000 blocks, and 16 for every top-level block | No further run is looked for |
| Everything in [document-model.md](document-model.md), "Limits" | | As said there |

## How the parser is set

The parser is `pulldown-cmark`. Switched on: tables, footnotes, task lists, strikethrough,
GitHub's callouts, wikilinks and math. Wikilinks are switched on so that `[[Page]]` can be
followed. Math is switched on so that the parser keeps its hands off what is between the dollar
signs; nothing is drawn as a formula.

Frontmatter is found by the rule on this page and not by the parser, which also takes `---`
lines further down a document for it.

Not switched on: smart punctuation (quotes and dashes stay as typed), attributes on headings,
definition lists, and `~` and `^` for subscript and superscript.

## How the profile is tested

The rendering cases in `conformance/` are written for Handbuck, by hand: at least one for every
row of the tables on this page, with the HTML it must give. The examples of the CommonMark and
GitHub specifications are not in the repository, and nothing under another licence than the
repository's is
([decision 0006](../adr/0006-the-rendering-cases-are-our-own.md)). That Markdown is read as those
specifications say is the parser's to show, and its own tests run their examples.

What no hand-written case can cover is held by a property: for generated Markdown, the text a
reader sees in the HTML is the text the parser reported, in the same order, and the HTML holds
no tag, attribute or address that is not on this page.

## Where the profile differs from the two specifications

Against CommonMark 0.31.2 and GitHub's specification 0.29:

| Where | CommonMark and GitHub | Handbuck |
|---|---|---|
| The HTML itself | `<pre><code class="language-rust">`, `<input type="checkbox">`, `id` on headings | The forms of the tables above |
| Raw HTML | GitHub removes a tag it does not allow and keeps what was inside | The tag is shown as text |
| Images | `<img src="…">` | No `src` |
| Addresses | Every address becomes a link | Only the kinds on the list |
| `---` at the top of a document | A rule | Frontmatter |
| `[[x]]` | Text, or a link to a definition named `[x]` | A link to the document `x` |
| `$…$` | Text, with emphasis read inside it | Text, with nothing read inside it |
| Web addresses without brackets | GitHub makes them links | Text |
| Footnotes | GitHub shows all notes at the end | Where they are written |
| HTML comments | Not shown | Shown as a note |

## What this asks of the document model

Written into [document-model.md](document-model.md) with the code:

- `frontmatter` is the block this page says, and only at the top.
- A heading's name is part of what makes two top-level blocks the same, as the number of a
  footnote is.
- A run of blocks is shown as one; keys stay on its top-level blocks.
