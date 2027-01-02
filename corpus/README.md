# The corpus

The documents the tests and the benchmarks run on. **Nothing here is, or may be, a real document of
anyone's work**: this repository is public.

| What | Where | Tracked by git |
|---|---|---|
| Generated documents | `corpus/generated/`, made by `node corpus/generate.mjs` | No. They are the same in every run, so they are made when needed |
| Variants of the generated documents | `corpus/generated/variants/`, made by the same command from `corpus/variants.mjs` | No. They are the same in every run too |
| Hostile documents | made inside the tests that need them (`crates/handbuck-core/tests/`) | No |

## Generated documents

| File | What it is |
|---|---|
| `document.md` | 2,007 lines: headings, paragraphs, lists, task lists, tables, code blocks, quotes |
| `document-20k.md` | 20,004 lines, about 2 MB: the large document the speed budgets name |
| `project/` | 245 small documents in folders |

`corpus/generate.test.mjs` holds the generator to these sizes and to its bytes: the test pins a
hash of every generated file, with its name. A number measured on these documents can therefore be
compared with an earlier one. A change to the generator that changes one byte fails the test; the
hash is then changed on purpose, and the numbers measured before are no longer comparable.

A document is named with `/` between the parts of its path on every system.

## Variants

Every generated document again, once for each of these, in `variants/<variant>/`. They are what
the tests of the document model run on, because the 245 documents of the project are one heading
and one paragraph each.

| Variant | What is different |
|---|---|
| `crlf` | Every line ends with `\r\n` |
| `mixed-endings` | Every third line ends with `\r\n`, the others with `\n` |
| `byte-order-mark` | The text starts with a byte-order mark |
| `no-last-ending` | The last line has no line ending |
| `tabs` | Nested list items and lines of code are indented with tabs |
| `emoji` | An emoji and a letter built from two characters in every line that has a word, so in every kind of block |
| `footnotes` | Footnotes: defined under their paragraph, at the end, over two lines, used without a definition, defined without a use |
| `link-definitions` | Every link is a reference, with its definition at the end or under the first heading |
| `readme` | The habits of a README as people and their tools write them: a centred opening in raw HTML with badges and a logo for a light and a dark screen, a paragraph in HTML that nobody closes, HTML comments, sections that open and close, a table in HTML with Markdown in its cells, a tag left open, forty-two link definitions at the end, and the marks of other dialects. Since 0.1.4, for the renderer |

`corpus/variants.test.mjs` pins their bytes by a hash, as for the documents they are made from.

**No test document comes from the web** (the owner, 2027-01-02;
[decision 0006](../docs/adr/0006-the-rendering-cases-are-our-own.md)). What real files would
have shown the renderer is written into the `readme` variant by hand, and a habit that turns up
later is added there.

## Git must not touch the bytes

`.gitattributes` marks everything under `corpus/` and `conformance/` so that git never converts a
line ending. A test document with Windows line endings must stay one.
