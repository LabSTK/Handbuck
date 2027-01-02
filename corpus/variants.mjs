// Makes the variants of the generated corpus: each generated document again with one thing
// about it changed that the document model must survive. Like the documents they are made from,
// they are the same on every machine and in every run, and are not stored.
//
//   node corpus/generate.mjs            writes them into corpus/generated/variants/<variant>/
//
// Nothing here is a real document.

import { posix } from 'node:path';
import { generate } from './generate.mjs';

const FENCE = /^```/;
const emojiAndCombined = '🦌e\u0301';

/** Calls `change(line, insideCode)` for every line that is not a fence, and joins the result. */
function eachLine(content, change) {
  let insideCode = false;
  return content
    .split('\n')
    .flatMap((line) => {
      if (FENCE.test(line)) {
        insideCode = !insideCode;
        return [line];
      }
      return change(line, insideCode);
    })
    .join('\n');
}

const isParagraph = (line, insideCode) => !insideCode && line !== '' && !/^(#|- |\d+\. |> |\||---| )/.test(line);

function mixedEndings(content) {
  const lines = content.split('\n');
  return lines.map((line, at) => (at === lines.length - 1 ? line : `${line}${at % 3 === 0 ? '\r\n' : '\n'}`)).join('');
}

/** An emoji, which is two 16-bit units, and a letter built from two characters, in every line that has a word. */
function emoji(content) {
  return eachLine(content, (line) => [line.replace(/[a-z]{4,}/, (word) => `${word}${emojiAndCombined}`)]);
}

/**
 * Footnotes: used and defined right after the paragraph, used and defined at the end of the
 * document, defined over two lines, used without a definition, and defined without a use.
 */
function footnotes(content) {
  const atTheEnd = [];
  let paragraph = 0;
  const body = eachLine(content, (line, insideCode) => {
    if (!isParagraph(line, insideCode)) return [line];
    paragraph++;
    if (paragraph % 4 !== 1) return [line];
    const name = `n${paragraph}`;
    const note = `[^${name}]: Note ${paragraph} of the handbook.`;
    const used = paragraph === 1 ? `${line}[^${name}][^missing]` : `${line}[^${name}]`;
    if (paragraph % 8 === 5) return [used, '', note];
    atTheEnd.push(paragraph % 3 === 0 ? `${note}\n    It has a second line.` : note);
    return [used];
  });
  return `${body.replace(/\n+$/, '')}\n\n${atTheEnd.join('\n\n')}\n\n[^unused]: Nobody points here.\n`;
}

/**
 * Every inline link becomes a reference, in turn `[text][name]` and `[name]`. The definitions
 * stand at the end, every second one with a title; the first one stands under the first heading.
 */
function linkDefinitions(content) {
  const names = [];
  let link = 0;
  const body = content.replace(/\[([a-z-]+)\]\(https:\/\/example\.com\/\1\)/g, (_, name) => {
    if (!names.includes(name)) names.push(name);
    return link++ % 2 === 0 ? `[${name}][${name}]` : `[${name}]`;
  });
  const definition = (name, at) =>
    at % 2 === 0 ? `[${name}]: https://example.com/${name}` : `[${name}]: https://example.com/${name} "About ${name}"`;
  const [first, ...rest] = names.map(definition);
  if (first === undefined) return body;
  const lines = body.replace(/\n+$/, '').split('\n');
  lines.splice(1, 0, '', first);
  return `${lines.join('\n')}\n${rest.length > 0 ? `\n${rest.join('\n')}\n` : ''}`;
}

/**
 * The habits of a README as people and their tools write them, around and inside the document:
 * a centred opening in raw HTML with badges and a logo for a light and a dark screen, a
 * paragraph in HTML that nobody closes, HTML comments, sections that open and close, a table in
 * HTML with Markdown in its cells, a tag left open, many link definitions at the end, and the
 * marks of other dialects. All of it is written here: nothing is taken from a real file.
 */
function readme(content) {
  const opening = [
    '<!-- This file is generated. markdownlint-disable MD033 MD041 -->',
    '',
    '<div align="center">',
    '',
    '<picture>',
    '  <source media="(prefers-color-scheme: dark)" srcset="docs/logo-dark.svg">',
    '  <img src="docs/logo.svg" alt="The handbook" width="240">',
    '</picture>',
    '',
    '[![build][build-badge]][build] [![licence](https://example.com/badge/licence.svg)](LICENSE)',
    '<a href="https://example.com/chat"><img src="https://example.com/badge/chat.svg" alt="chat" height="20"></a>',
    '',
    '**[Read](docs/) · [Install](#install) · <a href="https://example.com" target="_blank">Site</a>**',
    '',
    '</div>',
    '',
    '<p align="center">',
    '  <b>A handbook</b> for the <i>team</i>.<br>',
    '  <sub>Made with care</sub>',
    '',
    '> [!TIP] Read this first',
    '> A callout with a title, as another tool writes it.',
    '',
    ':::note',
    'A container of another dialect, with {{ a.template | tag }} and {% include "x.md" %}.',
    ':::',
    '',
    '## Install {#install .wide}',
    '',
    'It costs $5 and $6, or $x_1 + x_2$ in math. See [[Another page]] and ![[an embedded page]].',
    '',
  ];
  const ending = [
    '<table>',
    '<tr>',
    '<td>',
    '',
    '**Left** cell with `code`',
    '',
    '</td>',
    '<td valign="top" style="width: 50%">',
    '',
    '- right',
    '- cell',
    '',
    '</td>',
    '</tr>',
    '</table>',
    '',
    '</div>',
    '',
    '[build]: https://example.com/build',
    '[build-badge]: https://example.com/badge/build.svg "Build"',
    ...Array.from({ length: 40 }, (_, at) => `[ref-${at + 1}]: https://example.com/ref/${at + 1}`),
  ];
  let section = 0;
  let paragraph = 0;
  let open = false;
  const body = eachLine(content.replace(/\n+$/, ''), (line, insideCode) => {
    if (!insideCode && /^## /.test(line)) {
      section++;
      const before = open ? ['</details>', ''] : [];
      open = section % 3 === 1;
      if (open) return [...before, '<details>', `<summary>Section ${section}</summary>`, '', line];
      if (section % 3 === 2) return [...before, `<!-- section ${section} -->`, '', line];
      return [...before, line];
    }
    if (!isParagraph(line, insideCode)) return [line];
    paragraph++;
    if (paragraph % 7 === 3) return [`${line} Press <kbd>Ctrl</kbd>+<kbd>K</kbd> for H<sub>2</sub>O.<br>`];
    if (paragraph % 7 === 5) return [`${line} <b>Nobody closes this [ref-${(paragraph % 40) + 1}].`];
    return [line];
  });
  return `${opening.join('\n')}\n${body}\n\n${open ? '</details>\n\n' : ''}${ending.join('\n')}\n`;
}

/** Each variant by its name: what it makes of one generated document. */
export const VARIANTS = {
  crlf: (content) => content.replaceAll('\n', '\r\n'),
  'mixed-endings': mixedEndings,
  'byte-order-mark': (content) => `\uFEFF${content}`,
  'no-last-ending': (content) => content.replace(/\n+$/, ''),
  tabs: (content) => content.replace(/^(?: {2})+/gm, (indent) => '\t'.repeat(indent.length / 2)),
  emoji,
  footnotes,
  'link-definitions': linkDefinitions,
  readme,
};

/**
 * Every variant of every generated document, as [path inside the corpus, content]. The same on
 * every call and on every system: the parts of a path are separated by `/`.
 */
export function variants() {
  const files = generate();
  return Object.entries(VARIANTS).flatMap(([variant, change]) =>
    files.map(([path, content]) => [posix.join('variants', variant, path), change(content)]),
  );
}
