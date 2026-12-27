// T13 and speed gate 5, for a start the way a person starts the page: without the harness. Every
// other test of the built page loads it as the harness does, which also loads the harness's own
// files (finding 3 of the review of 0.1.0). Here the page is only opened, and what it asks of the
// place it was loaded from is held to an exact list.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { launchChrome } from '../../benchmarks/harness/chrome.mjs';
import { PAGE_ICON, requireBuilt, webBuild, workspaceVersion } from '../../benchmarks/harness/places.mjs';
import { serve } from '../../benchmarks/harness/server.mjs';

/** A file of the build without the part of its name that changes with its content. */
const named = (path) => path.replace(/-[A-Za-z0-9_-]{8}\.(js|css|wasm)$/, '-*.$1');

// What a start asks for: the page, one script, one style sheet, the worker's script, the core as
// WebAssembly, and the icon the page names, which the browser fetches by itself once the page is
// there.
const THE_PAGE = [
  '/',
  '/assets/core.worker-*.js',
  '/assets/handbuck_wasm_bg-*.wasm',
  '/assets/index-*.css',
  '/assets/index-*.js',
  PAGE_ICON,
];

// Protects T13 (the page reaches nothing but the place it came from) and speed gate 5 (the
// harness's two files are absent from a normal start).
test('a normal start of the built page asks for its own files and nothing else', async () => {
  const server = await serve(requireBuilt(webBuild));
  const browser = await launchChrome();
  try {
    const context = await browser.newContext();
    const requests = [];
    context.on('request', (request) => requests.push(request.url()));
    const page = await context.newPage();
    const iconWasRequested = page.waitForRequest((request) => new URL(request.url()).pathname === PAGE_ICON);
    await page.goto(server.url);
    await page.waitForFunction(
      (line) => document.querySelector('[data-role="version"]')?.textContent === line,
      `Version ${workspaceVersion()}`,
      { timeout: 10000 },
    );
    // The icon comes last, and the browser fetches it when it pleases: wait for that moment, in
    // the browser and at the server, not for a time.
    await iconWasRequested;
    await server.whenAsked((path) => path === PAGE_ICON);

    // Every request of the page and of its worker, as the browser reports them.
    assert.deepEqual(
      requests.filter((address) => !address.startsWith(server.url)),
      [],
    );
    assert.deepEqual(requests.map((address) => named(new URL(address).pathname)).sort(), THE_PAGE);

    // A browser does not report every request it makes by itself: one for `/favicon.ico` never
    // shows above. So the server is asked what it was asked for: the same files, each sent, and
    // nothing it does not have.
    assert.deepEqual(
      server
        .asked()
        .map((one) => `${one.answer} ${named(one.path)}`)
        .sort(),
      THE_PAGE.map((path) => `sent ${path}`),
    );
  } finally {
    await browser.close();
    await server.close();
  }
});
