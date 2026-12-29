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
