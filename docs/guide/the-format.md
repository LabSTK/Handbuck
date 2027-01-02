# The format, for people and agents who write these files with other tools

A Handbuck document is a plain Markdown file with the ending `.md`. Write it with any editor, a
script or an AI agent: nothing in it needs Handbuck, and Handbuck never asks you to write
anything its own way. This page says what Handbuck shows, so that what you write looks as you
mean it. The exact rules are in the specification,
[docs/spec/markdown-profile.md](../spec/markdown-profile.md).

## What you can rely on

- **Handbuck does not rewrite your file.** Opening and showing a document changes no byte of it.
  Your line endings, your indentation and your way of writing a list stay as they are.
- **What Handbuck does not understand is kept and shown as you wrote it.** It is never dropped.
- **Nothing in a document runs, and nothing loads by itself.** A script is shown as text. An
  image from the web waits until the person allows such images for the project.

## Write this

It is CommonMark with GitHub's additions. All of it reads the same on GitHub.

````markdown
---
title: The report
tags: [budget, 2027]
---

# The report

A paragraph with *emphasis*, **strong emphasis**, ~~struck text~~ and `code`.
A [link](https://example.org "with a title"), and a link to [another document](notes/plan.md#budget).

> [!NOTE]
> A callout. Also TIP, IMPORTANT, WARNING and CAUTION.

- a list
- [ ] a task that is open
- [x] a task that is done

| Year | Sum |
|:-----|----:|
| 2026 |  12 |

```rust
fn main() {}
```

```mermaid
graph TD; A --> B
```

![what the picture shows](pictures/deer.png "A title")

A claim with a footnote.[^1]

[^1]: The note, written where you like.
````

| For | Write | Not |
|---|---|---|
| Highlight, subscript, superscript | `<mark>text</mark>`, `H<sub>2</sub>O`, `x<sup>2</sup>` | `==text==`, `H~2~O`, `x^2^` |
| An image with a size | `<img src="pictures/deer.png" width="300" alt="a deer">` | `![a deer](deer.png){width=300}` |
| A section that opens and closes | `<details>`, then `<summary>Title</summary>`, a blank line, Markdown, a blank line, `</details>` | `:::` containers |
| A link to another document | `[the plan](notes/plan.md)`, relative to the document | An address that starts with `file:` |
| A link to a heading | `[the budget](plan.md#budget)` | |
| A spot to link to that is no heading | `<a id="spot"></a>`, then `plan.md#spot` | `{#spot}` |
| A web address in the text | `<https://example.org>` | `https://example.org` alone, which stays text |
| Settings of the document | Frontmatter at the very top | |

## Frontmatter

Two lines of `---`, the first as the very first line of the file. Between them, one setting to a
line:

```yaml
title: The report
date: 2027-01-02
tags: [budget, 2027]
authors:
  - Ada
  - Grace
```

Handbuck shows these as a header. It reads this much and no more. Frontmatter that holds
anything else, such as a setting inside a setting or a value over several lines, is not wrong: it
is shown as you wrote it, as source, and kept.

## The name of a heading

`## Budget & Plan` is reached with `#budget--plan`: small letters, only letters, digits, `-` and
`_` kept, and a `-` for every space. The second heading with the same name gets `-1`, the third
`-2`. This is GitHub's rule.

## Raw HTML

These tags are shown as what they mean: `a`, `abbr`, `b`, `bdo`, `blockquote`, `br`, `caption`,
`cite`, `code`, `dd`, `del`, `details`, `dfn`, `div`, `dl`, `dt`, `em`, `figcaption`, `figure`,
`h1` to `h6`, `hr`, `i`, `img`, `ins`, `kbd`, `li`, `mark`, `ol`, `p`, `pre`, `q`, `rp`, `rt`,
`ruby`, `s`, `samp`, `small`, `span`, `strike`, `strong`, `sub`, `summary`, `sup`, `table`,
`tbody`, `td`, `tfoot`, `th`, `thead`, `time`, `tr`, `tt`, `u`, `ul`, `var`, `wbr`.

- **Any other tag is shown as text.** `<script>`, `<style>`, `<iframe>`, `<picture>` and the
  like appear as the characters you typed.
- Of attributes, these are kept: `title`, `lang`, `dir` and `align` on every tag; `href` and
  `id` on `a`; `src`, `alt`, `width` and `height` on `img`; `colspan`, `rowspan` and `valign` on
  table cells; `start` on `ol`; `open` on `details`; `datetime` on `time`. Every other
  attribute is left out of what is shown: `class`, `style` and everything that starts with `on`.
- A link may lead to `http:`, `https:` and `mailto:` addresses and to files of the project. An
  image may come from `http:`, `https:` and from a file. Anything else, `javascript:` and
  `data:` among them, is shown as text.
- Close what you open. A tag that is left open is closed for you at the end of its paragraph or
  block, so it cannot change the rest of the document.
- `<!-- a comment -->` is shown as a note, set apart from the text.

## What is shown as you wrote it

| You write | Handbuck shows |
|---|---|
| `$x^2$`, `$$…$$` | The same characters. Math is not drawn yet |
| `[[Page]]` | A link to the document of that name. Prefer `[Page](page.md)`, which every tool follows |
| `![[Page]]` | The same characters |
| `{++new++}`, `{--old--}`, `{~~old~>new~~}`, `{>>note<<}` | The same characters |
| A fenced block in a language Handbuck does not draw | A plain code block |
| `[name]: address` a second time for the same name | That line, as source. The first one is used |
| More than 100 levels of lists and quotes inside each other | What is deeper, as source |

## For an agent that edits a document while a person reads it

Change only the lines you mean to change, and write the file whole. Handbuck compares the new
text with the old one and redraws the blocks that differ. A blank line between two blocks keeps
them two blocks: a line put directly under a paragraph becomes part of that paragraph.
