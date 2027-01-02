import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { test } from 'node:test';
import { generate } from './generate.mjs';
import { VARIANTS, variants } from './variants.mjs';

const digest = (files) => {
  const hash = createHash('sha256');
  for (const [path, content] of files) hash.update(path).update('\0').update(content).update('\0');
  return hash.digest('hex');
};
const made = new Map(variants());
const of = (variant, name = 'document.md') => made.get(`variants/${variant}/${name}`);
const original = new Map(generate()).get('document.md');

// Protects the corpus: the variants are the same bytes in every run and on every machine, like
// the documents they are made from. A change to one byte fails here and is then made on purpose.
test('the variants of the corpus are the bytes they have always been', () => {
  // The eight variants of 0.1.2 are pinned by themselves, so that a variant added later leaves
  // their hash as it was.
  const isReadme = ([path]) => path.startsWith('variants/readme/');
  assert.equal(
    digest(variants().filter((file) => !isReadme(file))),
    '55097ce748bbdd0edcefe8fbf96fc31832eb5e193240d3af1010363ec66c2cc9',
  );
  assert.equal(digest(variants().filter(isReadme)), 'b8fd0228d821806cb46076248374adaaf68496c0a869c0c9c6b0e05a803614b2');
});

// Protects T6 and T3 for the renderer (decision record 0006): no test document comes from the
// web, so the habits of real READMEs are written into this variant, and each must be in it.
test('the readme variant holds the habits of a README', () => {
  const document = of('readme');
  for (const habit of [
    '<!-- This file is generated.',
    '<div align="center">\n\n<picture>',
    '<source media="(prefers-color-scheme: dark)" srcset=',
    '[![build][build-badge]][build]',
    '<a href="https://example.com/chat"><img src=',
    '<p align="center">\n',
    '> [!TIP] Read this first',
    ':::note',
    '{% include "x.md" %}',
    '{#install .wide}',
    '$x_1 + x_2$',
    '[[Another page]]',
    '<details>\n<summary>Section 1</summary>\n\n## ',
    '\n</details>\n',
    '<!-- section 2 -->',
    '<kbd>Ctrl</kbd>',
    '<b>Nobody closes this [ref-',
    '<td valign="top" style="width: 50%">\n\n- right',
    '</table>\n\n</div>\n',
    '[build-badge]: https://example.com/badge/build.svg "Build"',
    '[ref-40]: https://example.com/ref/40\n',
  ]) {
    assert.ok(document.includes(habit), `the readme variant has no ${habit}`);
  }
  // Every section that is opened is closed, and nothing of the document it was made from is lost.
  assert.equal(document.split('<details>').length, document.split('</details>').length);
  for (const line of original.split('\n').filter((line) => /^#+ /.test(line))) {
    assert.ok(document.includes(`\n${line}\n`), `the heading ${line} is gone`);
  }
});

// Protects the corpus: every generated document has every variant, named with `/` on every system.
test('every generated document has every variant', () => {
  const names = Object.keys(VARIANTS);
  assert.deepEqual(names, [
    'crlf',
    'mixed-endings',
    'byte-order-mark',
    'no-last-ending',
    'tabs',
    'emoji',
    'footnotes',
    'link-definitions',
    'readme',
  ]);
  assert.equal(made.size, generate().length * names.length);
  assert.deepEqual(
    [...made.keys()].filter((name) => name.includes('\\')),
    [],
  );
});

// Protects T1 and T2 at the level of the model: the tests of the document model need documents
// with each of these in them, and the variants are where they come from.
test('each variant holds what it is named after', () => {
  assert.ok(!/(^|[^\r])\n/.test(of('crlf')), 'a line of the crlf variant ends with \\n alone');
  assert.equal(of('crlf').replaceAll('\r\n', '\n'), original);

  assert.ok(/\r\n/.test(of('mixed-endings')) && /[^\r]\n/.test(of('mixed-endings')));
  assert.equal(of('mixed-endings').replaceAll('\r\n', '\n'), original);

  assert.equal(of('byte-order-mark'), `\uFEFF${original}`);

  assert.ok(!of('no-last-ending').endsWith('\n'));
  assert.ok(original.startsWith(of('no-last-ending')));
  assert.match(original.slice(of('no-last-ending').length), /^\n+$/);

  assert.ok(/^\t+- /m.test(of('tabs')), 'no nested list item is indented with a tab');
  assert.ok(/^\t+[a-z]/m.test(of('tabs')), 'no line of code is indented with a tab');
  assert.ok(!/^ {2}/m.test(of('tabs')));

  assert.ok(/\[\^[a-z0-9-]+\]: /.test(of('footnotes')), 'no footnote is defined');
  assert.ok(of('footnotes').includes('[^missing]'), 'no footnote is used without a definition');
  assert.ok(/\[\^[a-z0-9-]+\][^:]/.test(of('footnotes')), 'no footnote is used');

  assert.ok(/^\[[a-z-]+\]: https:\/\/example\.com\//m.test(of('link-definitions')));
  assert.ok(/\]\[[a-z-]+\]/.test(of('link-definitions')), 'no link is written as a reference');
  assert.ok(!of('link-definitions').includes('](https://'), 'a link is still written inline');
});

// Protects the positions of the model: an emoji, which is two 16-bit units, and a letter built
// from two characters stand in every kind of block the generator knows.
test('the emoji variant has an emoji in every kind of block', () => {
  const lines = of('emoji').split('\n');
  const kinds = {
    heading: /^#+ /,
    'list item': /^- (?!\[)/,
    'nested list item': /^ {2}- /,
    'numbered item': /^\d+\. /,
    task: /^- \[[ x]\] /,
    'table row': /^\| /,
    quote: /^> /,
    code: /^ *[a-z]+\S*_[a-z]+\S*\(/,
    paragraph: /^(?!```)[A-Z*`[]/,
  };
  for (const [kind, pattern] of Object.entries(kinds)) {
    const matching = lines.filter((line) => pattern.test(line));
    assert.ok(matching.length > 0, `the document has no ${kind}`);
    const without = matching.filter((line) => !line.includes('🦌e\u0301'));
    assert.deepEqual(without, [], `a ${kind} has no emoji`);
  }
});
