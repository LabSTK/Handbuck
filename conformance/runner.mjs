// Reads the conformance cases and compares what a subject makes of each with what the case
// expects, byte for byte. The subject is handed in: for the WebAssembly core it is a function
// that asks the page in Chrome (`tests/built/conformance.test.mjs`); for this runner's own
// tests it is a stand-in. The native core runs the same cases from Rust
// (`crates/handbuck-core/tests/conformance.rs`). The format is in `docs/spec/conformance.md`.

import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const casesFolder = join(dirname(fileURLToPath(import.meta.url)), 'cases');

/**
 * What `case.json` says of a case: its kind, and what it protects. Both are required. The runner
 * in Rust refuses the same cases with the same words.
 */
function describe(folder, name) {
  let text;
  try {
    text = readFileSync(join(folder, name, 'case.json'), 'utf8');
  } catch {
    throw new Error(`case ${name}: there is no case.json`);
  }
  let described;
  try {
    described = JSON.parse(text);
  } catch {
    throw new Error(`case ${name}: case.json is not JSON`);
  }
  if (typeof described?.kind !== 'string') throw new Error(`case ${name}: case.json names no kind`);
  if (typeof described.protects !== 'string' || described.protects.trim() === '') {
    throw new Error(`case ${name}: case.json does not say what the case protects`);
  }
  return described;
}

/** Every case in a folder, by name: its kind, its input and the bytes that must result. */
export function readCases(folder = casesFolder) {
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort()
    .map((name) => {
      const files = readdirSync(join(folder, name));
      const one = (stem) => {
        const matching = files.filter((file) => file.startsWith(`${stem}.`));
        if (matching.length !== 1) throw new Error(`case ${name}: expected one file named ${stem}.*`);
        return readFileSync(join(folder, name, matching[0]));
      };
      const { kind } = describe(folder, name);
      return { name, kind, input: one('input'), expected: one('expected') };
    });
}

/**
 * Runs the cases against a subject: `(kind, input) => bytes`, or null for a kind it does not
 * know. Returns the failures. A kind the subject does not know fails; it is not skipped.
 */
export async function runCases(cases, subject) {
  const failures = [];
  for (const { name, kind, input, expected } of cases) {
    const actual = await subject(kind, input);
    if (actual === null || actual === undefined) {
      failures.push({ name, reason: `the subject does not know the kind "${kind}"` });
    } else if (!Buffer.from(actual).equals(expected)) {
      failures.push({
        name,
        reason: 'the bytes differ',
        expected: expected.toString('utf8'),
        actual: Buffer.from(actual).toString('utf8'),
      });
    }
  }
  return failures;
}
