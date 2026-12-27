import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { readCases, runCases } from './runner.mjs';

// A stand-in for the core: the kind "upper" gives the input in capital letters.
const standIn = (kind, input) => (kind === 'upper' ? Buffer.from(input.toString('utf8').toUpperCase()) : null);

function withCases(cases, work) {
  const folder = mkdtempSync(join(tmpdir(), 'handbuck-conformance-'));
  try {
    for (const [name, files] of Object.entries(cases)) {
      mkdirSync(join(folder, name));
      for (const [file, content] of Object.entries(files)) writeFileSync(join(folder, name, file), content);
    }
    return work(folder);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

const upper = (input, expected) => ({
  'case.json': '{ "kind": "upper", "protects": "the runner" }',
  'input.txt': input,
  'expected.txt': expected,
});

// Protects the conformance runner: cases are read from files, and one that agrees passes.
test('a case that agrees passes', async () => {
  await withCases({ a: upper('deer', 'DEER') }, async (folder) => {
    const cases = readCases(folder);
    assert.deepEqual(
      cases.map((one) => [one.name, one.kind]),
      [['a', 'upper']],
    );
    assert.deepEqual(await runCases(cases, standIn), []);
  });
});

// Protects the conformance runner: one differing byte, here a line ending, is a failure.
test('a case that differs by one byte fails', async () => {
  await withCases({ a: upper('deer', 'DEER'), b: upper('deer', 'DEER\n') }, async (folder) => {
    const failures = await runCases(readCases(folder), standIn);
    assert.deepEqual(failures, [{ name: 'b', reason: 'the bytes differ', expected: 'DEER\n', actual: 'DEER' }]);
  });
});

// Protects the conformance runner: a kind the subject does not know fails; it is not skipped.
test('an unknown kind fails', async () => {
  const lower = { ...upper('DEER', 'deer'), 'case.json': '{ "kind": "lower", "protects": "the runner" }' };
  await withCases({ a: lower }, async (folder) => {
    const failures = await runCases(readCases(folder), standIn);
    assert.equal(failures.length, 1);
    assert.match(failures[0].reason, /does not know the kind "lower"/);
  });
});

// Protects the conformance runner: a case with a missing file is an error, not a pass.
test('a case without its expected file is an error', async () => {
  const described = '{ "kind": "upper", "protects": "the runner" }';
  await withCases({ a: { 'case.json': described, 'input.txt': 'deer' } }, async (folder) => {
    assert.throws(() => readCases(folder), /expected one file named expected/);
  });
});

// Protects the test rules (finding 10 of the review of 0.1.0): every case says what it protects.
// A case that does not is an error, not a case that runs.
test('a case that does not say what it protects is an error', async () => {
  for (const described of [
    '{ "kind": "upper" }',
    '{ "kind": "upper", "protects": "" }',
    '{ "kind": "upper", "protects": 7 }',
  ]) {
    await withCases({ a: { ...upper('deer', 'DEER'), 'case.json': described } }, async (folder) => {
      assert.throws(() => readCases(folder), /case a: case\.json does not say what the case protects/, described);
    });
  }
});

// Protects the agreement of the two runners (finding 10 of the review of 0.1.0): a case is
// described by the file `case.json` and by no other file whose name starts with `case.`.
test('a case described by another file than case.json is an error', async () => {
  const { 'case.json': described, ...files } = upper('deer', 'DEER');
  await withCases({ a: { ...files, 'case.txt': described } }, async (folder) => {
    assert.throws(() => readCases(folder), /case a: there is no case\.json/);
  });
});
