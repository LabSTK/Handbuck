# The corpus

The documents the tests and the benchmarks run on. **Nothing here is, or may be, a real document of
anyone's work**: this repository is public.

| What | Where | Tracked by git |
|---|---|---|
| Generated documents | `corpus/generated/`, made by `node corpus/generate.mjs` | No. They are the same in every run, so they are made when needed |
| Real documents from public repositories, at pinned commits | `corpus/fetched/`, from P02 | No. Fetched by an explicit command, never by a check |
| The examples of the CommonMark and GitHub specifications | here, from P02, with their licences in `NOTICE` | Yes |
| Hostile files | made by a script, from P01 | No |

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

## Git must not touch the bytes

`.gitattributes` marks everything under `corpus/` and `conformance/` so that git never converts a
line ending. A test document with Windows line endings must stay one.
