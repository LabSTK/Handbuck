// T2 (the owner's decision of 2026-12-30): the builds that ship check the core's arithmetic. A
// sum that does not fit its number stops the core; it never becomes another number, and with it
// another place in a person's text. In 0.1.2 the core of the page turned 4294967295 + 5 into 4.
//
// A core that is built with the checks holds the words it stops with, and one built without them
// does not: that is what this test reads. The desktop app is not read for them: its program links
// none of the core's arithmetic yet, so it holds the words in neither case. `cargo xtask check`
// holds the setting for both builds in `Cargo.toml`.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { relative } from 'node:path';
import { test } from 'node:test';
import { filesUnder } from '../../benchmarks/harness/files.mjs';
import { requireBuilt, root, webBuild } from '../../benchmarks/harness/places.mjs';

// Protects T2: the core of the built page stops on a sum or a difference that does not fit.
test('the core of the built page checks its arithmetic', () => {
  const cores = filesUnder(requireBuilt(webBuild)).filter((file) => file.endsWith('.wasm'));
  assert.equal(cores.length, 1, 'the built page holds one core as WebAssembly');
  const bytes = readFileSync(cores[0]);
  for (const words of ['attempt to add with overflow', 'attempt to subtract with overflow']) {
    assert.ok(
      bytes.includes(words),
      `${relative(root, cores[0])} does not hold "${words}": the core was built without overflow checks`,
    );
  }
});
