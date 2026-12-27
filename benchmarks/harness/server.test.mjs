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
        { path: '/', answer: 'sent' },
        { path: '/core.wasm', answer: 'sent' },
        { path: '/favicon.ico', answer: 'not found' },
      ]);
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
        { path: '/', answer: 'sent' },
      ]);
    } finally {
      await server.close();
    }
  });
});
