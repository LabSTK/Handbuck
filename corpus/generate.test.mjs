import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { test } from 'node:test';
import { generate } from './generate.mjs';

const digest = (files) => {
  const hash = createHash('sha256');
  for (const [path, content] of files) hash.update(path).update('\0').update(content).update('\0');
  return hash.digest('hex');
};

// Protects the corpus: the generated documents are the same in every run, so a number measured
// on them can be compared with an earlier one.
test('the generated corpus is the same in every run', () => {
  assert.equal(digest(generate()), digest(generate()));
});

// Protects the corpus: the documents the budgets name have the sizes the plan names.
test('the generated corpus has the documents the budgets name', () => {
  const files = new Map(generate());
  const lines = (name) => files.get(name).split('\n').length - 1;
  assert.equal(lines('document.md'), 2007);
  assert.equal(lines('document-20k.md'), 20004);
  assert.equal([...files.keys()].filter((name) => name.startsWith('project')).length, 245);
});
