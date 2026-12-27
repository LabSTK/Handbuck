// The `Bridge` specification, "When the core cannot be reached": the request fails, and the page
// says that the core did not answer. Finding 4 of the review of 0.1.0: the built page showed
// "Version …" for ever. The page is started the way a person starts it, without the harness.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { launchChrome } from '../../benchmarks/harness/chrome.mjs';
import { requireBuilt, webBuild } from '../../benchmarks/harness/places.mjs';
import { serve } from '../../benchmarks/harness/server.mjs';

// The sentence of `ui/src/messages.ts`, as a person reads it.
const CORE_DID_NOT_ANSWER = 'The core of Handbuck did not answer.';

/** Loads the built page from a server that refuses some of its files, and returns what it shows. */
async function shownWhenRefused(refuse) {
  const server = await serve(requireBuilt(webBuild), { refuse });
  const browser = await launchChrome();
  try {
    const page = await (await browser.newContext()).newPage();
    await page.goto(server.url);
    const line = () => page.evaluate(() => document.querySelector('[data-role="version"]')?.textContent ?? null);
    try {
      await page.waitForFunction(
        (sentence) => document.querySelector('[data-role="version"]')?.textContent === sentence,
        CORE_DID_NOT_ANSWER,
        { timeout: 10000 },
      );
    } catch {
      // What it shows instead is the message of the failed test.
    }
    const refused = server.asked().filter((one) => one.answer === 'refused');
    assert.ok(refused.length > 0, 'the page asked for nothing that was refused');
    return await line();
  } finally {
    await browser.close();
    await server.close();
  }
}

// Protects the Bridge specification: the WebAssembly cannot be loaded.
test('the page says so when the core as WebAssembly cannot be loaded', async () => {
  assert.equal(await shownWhenRefused((path) => path.endsWith('.wasm')), CORE_DID_NOT_ANSWER);
});

// Protects the Bridge specification: the worker that holds the core cannot be loaded.
test('the page says so when the script of the worker cannot be loaded', async () => {
  assert.equal(await shownWhenRefused((path) => /\/core\.worker-[^/]*\.js$/.test(path)), CORE_DID_NOT_ANSWER);
});
