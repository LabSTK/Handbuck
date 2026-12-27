// Private data (finding 5 of the review of 0.1.0): a build names no folder of the machine it was
// built on. The home folder holds the account's name, and the built app and the WebAssembly of
// the built page carried it in the places of their dependencies' error messages.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { relative } from 'node:path';
import { test } from 'node:test';
import { filesUnder } from '../../benchmarks/harness/files.mjs';
import { builtApp, requireBuilt, root, webBuild } from '../../benchmarks/harness/places.mjs';

// What may not be in a build, with a name for the report: a failure names the file and the kind
// of folder, never the folder itself.
const FOLDERS = [
  ['the home folder', homedir()],
  ['the folder of the repository', root],
];

/** The files under a folder that name one of the builder's folders, as "file: which folder". */
function filesThatNameAFolder(folder) {
  const found = [];
  for (const file of filesUnder(folder)) {
    const bytes = readFileSync(file);
    for (const [name, path] of FOLDERS) {
      if (bytes.includes(path)) found.push(`${relative(root, file)}: ${name}`);
    }
  }
  return found;
}

// Protects the rule about private data: every file of the built page.
test('the built page names no folder of the machine it was built on', () => {
  assert.deepEqual(filesThatNameAFolder(requireBuilt(webBuild)), []);
});

// Protects the rule about private data: every file of the built desktop app, its program first.
test('the built desktop app names no folder of the machine it was built on', () => {
  const app = builtApp();
  requireBuilt(app.program);
  assert.deepEqual(filesThatNameAFolder(app.bundle), []);
});
