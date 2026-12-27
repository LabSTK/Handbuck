import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readOptions } from './options.mjs';

// Protects the benchmark's command line: what each way of calling it asks for.
test('the options of the benchmark are read', () => {
  assert.deepEqual(readOptions([]), { record: false, twice: false, accept: [] });
  assert.deepEqual(readOptions(['--record']), { record: true, twice: false, accept: [] });
  assert.deepEqual(readOptions(['--twice']), { record: false, twice: true, accept: [] });
  assert.deepEqual(readOptions(['--record', '--accept', 'app.shell', '--accept', 'app.version']), {
    record: true,
    twice: false,
    accept: ['app.shell', 'app.version'],
  });
});

// Protects speed gate 2 (the owner's answer of 2026-12-27): accepting a worse number is said in
// so many words, with the measure, and only when the numbers are recorded. Anything else is
// refused before a window is opened.
test('an option that says too little or too much is refused', () => {
  assert.throws(() => readOptions(['--accept', 'app.shell']), /--accept is only for --record/);
  assert.throws(() => readOptions(['--record', '--accept']), /--accept needs the name of a measure/);
  assert.throws(() => readOptions(['--record', '--accept', '--twice']), /--accept needs the name of a measure/);
  assert.throws(() => readOptions(['--record', '--twice']), /--twice records nothing/);
  assert.throws(() => readOptions(['--recrod']), /unknown option --recrod/);
});
