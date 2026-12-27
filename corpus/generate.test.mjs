import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { test } from 'node:test';
import { generate } from './generate.mjs';

const digest = (files) => {
  const hash = createHash('sha256');
  for (const [path, content] of files) hash.update(path).update('\0').update(content).update('\0');
  return hash.digest('hex');
};

// Protects the corpus (finding 9 of the review of 0.1.0): the generated documents are the same
// bytes in every run, on every machine and in every version, so a number measured on them can be
// compared with an earlier one. A change to the generator that changes one byte fails here; the
// hash is then changed on purpose, and the numbers measured before are no longer comparable.
test('the generated corpus is the bytes it has always been', () => {
  assert.equal(digest(generate()), 'c108e0eb481cf706958cd84ec35335f3d9f81d276bfdc1d4d1afe5bd83c355df');
  assert.equal(digest(generate()), digest(generate()));
});

// Protects the corpus on three systems: a document is named with `/` between the parts of its
// path, whatever the system separates them with, so the hash above is the same everywhere.
test('the documents of the generated corpus are named the same on every system', () => {
  const names = generate().map(([path]) => path);
  assert.deepEqual(
    names.filter((name) => name.includes('\\')),
    [],
  );
  assert.ok(names.some((name) => /^project\/[a-z]+\/[a-z-]+-\d+\/[a-z-]+-\d+\.md$/.test(name)));
});

// Protects the corpus: the documents the budgets name have the sizes the plan names.
test('the generated corpus has the documents the budgets name', () => {
  const files = new Map(generate());
  const lines = (name) => files.get(name).split('\n').length - 1;
  assert.equal(lines('document.md'), 2007);
  assert.equal(lines('document-20k.md'), 20004);
  assert.equal([...files.keys()].filter((name) => name.startsWith('project')).length, 245);
});
