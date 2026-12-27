// The release build (the owner, 2026-12-27; item 11 of the review of 0.1.0) holds none of the
// code that reports to the benchmark harness and to the tests that drive the built app and page.
// It cannot report, so it is checked by what it does not hold. `cargo xtask build --release`
// ends with these checks; run on the debug build, which holds all of it, every one of them fails.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { basename, relative } from 'node:path';
import { test } from 'node:test';
import { filesUnder } from '../../benchmarks/harness/files.mjs';
import { appInterface, builtApp, requireBuilt, root, webBuild } from '../../benchmarks/harness/places.mjs';

// What the shell's measuring code is known by: the variables it reads, its command, and the two
// files of the harness among the files of the interface that the program names.
const OF_THE_SHELL = ['HANDBUCK_HARNESS', 'harness_report', '/assets/harness-', '/assets/contract-'];
// What the page's measuring code is known by: what it reads, what it writes, its command, and the
// address its policy probe tries.
const OF_THE_PAGE = ['__handbuckHarness', '__handbuckReport', 'harness_report', 'handbuck-policy-probe'];

/** The files of a folder that hold one of the texts, as "file: text". */
function filesThatHold(folder, texts) {
  const found = [];
  for (const file of filesUnder(folder)) {
    const bytes = readFileSync(file);
    for (const text of texts) {
      if (bytes.includes(text)) found.push(`${relative(root, file)}: ${text}`);
    }
  }
  return found;
}

/** The files of a folder that are the harness's own: its page code and the `Bridge` contract. */
const filesOfTheHarness = (folder) =>
  filesUnder(folder)
    .filter((file) => /^(harness|contract)-/.test(basename(file)))
    .map((file) => relative(root, file));

// Protects T8 without its exception: the release app reads no variable of the harness, writes no
// report, and has no command for one.
test('the program of the release app holds none of the measuring code', () => {
  const app = builtApp();
  requireBuilt(app.program);
  assert.deepEqual(filesThatHold(app.bundle, OF_THE_SHELL), []);
});

// Protects T13 and speed gate 5 for the release build: the page has neither of the harness's two
// files, and nothing in it reads what the harness sets.
test('the release page has no file of the harness and reads nothing of it', () => {
  requireBuilt(webBuild);
  assert.deepEqual(filesOfTheHarness(webBuild), []);
  assert.deepEqual(filesThatHold(webBuild, OF_THE_PAGE), []);
});

// Protects the same for the interface inside the release app. The shell embeds this folder
// compressed, so the folder is read and not the program.
test('the interface inside the release app has no file of the harness and reads nothing of it', () => {
  requireBuilt(appInterface);
  assert.deepEqual(filesOfTheHarness(appInterface), []);
  assert.deepEqual(filesThatHold(appInterface, OF_THE_PAGE), []);
});
