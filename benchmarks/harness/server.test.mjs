import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { serve } from './server.mjs';

async function withPage(work) {
  const folder = mkdtempSync(join(tmpdir(), 'handbuck-server-'));
  try {
    writeFileSync(join(folder, 'index.html'), '<!doctype html><title>stand-in</title>');
    writeFileSync(join(folder, 'core.wasm'), 'not really WebAssembly');
    return await work(folder);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

// Protects the tests of the built page: the server keeps what it was asked for and how it
// answered, in order, so that a test can hold a page to an exact list.
test('the server keeps what it was asked for', async () => {
  await withPage(async (folder) => {
    const server = await serve(folder);
    try {
      assert.equal((await fetch(server.url)).status, 200);
      assert.equal((await fetch(`${server.url}core.wasm?first`)).status, 200);
      assert.equal((await fetch(`${server.url}favicon.ico`)).status, 404);
      assert.deepEqual(server.asked(), [
        { path: '/', answer: 'sent', bytes: 38 },
        { path: '/core.wasm', answer: 'sent', bytes: 22 },
        { path: '/favicon.ico', answer: 'not found' },
      ]);
      assert.equal(server.sent(), 60);
    } finally {
      await server.close();
    }
  });
});

// Protects the tests of the built page: a file the test tells the server to refuse gets no
// answer at all, as when the network fails, and the other files are served as before.
test('a refused file gets no answer', async () => {
  await withPage(async (folder) => {
    const server = await serve(folder, { refuse: (path) => path.endsWith('.wasm') });
    try {
      await assert.rejects(fetch(`${server.url}core.wasm`));
      assert.equal((await fetch(server.url)).status, 200);
      assert.deepEqual(server.asked(), [
        { path: '/core.wasm', answer: 'refused' },
        { path: '/', answer: 'sent', bytes: 38 },
      ]);
    } finally {
      await server.close();
    }
  });
});

// Protects the tests of the built page from sleeping: a test waits for the moment the server is
// asked for a file, whether that was before the test began to wait or comes after.
test('a test can wait until the server is asked for a file', async () => {
  await withPage(async (folder) => {
    const server = await serve(folder);
    try {
      const later = server.whenAsked((path) => path.endsWith('.wasm'));
      await fetch(server.url);
      await fetch(`${server.url}core.wasm`);
      assert.deepEqual(await later, { path: '/core.wasm', answer: 'sent', bytes: 22 });
      assert.deepEqual(await server.whenAsked((path) => path === '/'), { path: '/', answer: 'sent', bytes: 38 });
    } finally {
      await server.close();
    }
  });
});
