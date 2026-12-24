// Runs the conformance cases against the core as WebAssembly, in Chrome, from the built page's
// own worker file. The native core runs the same cases in
// `crates/handbuck-core/tests/conformance.rs`.

import assert from 'node:assert/strict';
import { readdirSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { launchChrome } from '../../benchmarks/harness/chrome.mjs';
import { requireBuilt, webBuild } from '../../benchmarks/harness/places.mjs';
import { serve } from '../../benchmarks/harness/server.mjs';
import { readCases, runCases } from '../../conformance/runner.mjs';

// Protects the agreement of the two builds of the core: every conformance case passes on the
// WebAssembly core.
test('the WebAssembly core passes every conformance case in Chrome', async () => {
  const workerFile = readdirSync(join(requireBuilt(webBuild), 'assets')).find((file) =>
    /^core\.worker-.*\.js$/.test(file),
  );
  assert.ok(workerFile, 'the built page has no worker file for the core');
  const server = await serve(webBuild);
  const browser = await launchChrome();
  try {
    const page = await (await browser.newContext()).newPage();
    await page.goto(server.url);
    await page.evaluate((address) => {
      const worker = new Worker(address, { type: 'module' });
      const waiting = new Map();
      let nextId = 1;
      worker.addEventListener('message', (event) => {
        waiting.get(event.data.id)?.(event.data.output);
        waiting.delete(event.data.id);
      });
      window.conformanceProduce = (kind, input) =>
        new Promise((resolve) => {
          const id = nextId++;
          waiting.set(id, (output) => resolve(output === null ? null : Array.from(output)));
          worker.postMessage({ id, conformance: { kind, input: new Uint8Array(input) } });
        });
    }, `./assets/${workerFile}`);

    const subject = async (kind, input) => {
      const output = await page.evaluate(
        ([kind, input]) => window.conformanceProduce(kind, input),
        [kind, Array.from(input)],
      );
      return output === null ? null : Buffer.from(output);
    };
    const cases = readCases();
    assert.ok(cases.length > 0, 'no conformance cases were found');
    assert.deepEqual(await runCases(cases, subject), []);
    // The runner must be able to fail here too: a kind the core does not know is not a pass.
    assert.equal(await subject('no_such_kind', Buffer.from('')), null);
  } finally {
    await browser.close();
    await server.close();
  }
});
