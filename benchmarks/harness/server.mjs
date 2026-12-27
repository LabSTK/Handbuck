// Serves a built page from this machine, compressed as a web server would, on 127.0.0.1 only.

import { existsSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, normalize, resolve, sep } from 'node:path';
import { brotliCompressSync, gzipSync, constants as zlib } from 'node:zlib';

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
};
const COMPRESSIBLE = /^(text\/|application\/(json|wasm)|image\/svg)/;

/**
 * `refuse` is for tests: a path it says yes to gets no answer at all, as when the network fails.
 */
export async function serve(folder, { refuse = () => false } = {}) {
  const cache = new Map();
  const load = (file) => {
    let entry = cache.get(file);
    if (entry) return entry;
    const raw = readFileSync(file);
    const type = TYPES[extname(file).toLowerCase()] ?? 'application/octet-stream';
    entry = { raw, type };
    if (COMPRESSIBLE.test(type) && raw.length > 256) {
      entry.br = brotliCompressSync(raw, {
        params: { [zlib.BROTLI_PARAM_QUALITY]: 9, [zlib.BROTLI_PARAM_SIZE_HINT]: raw.length },
      });
      entry.gzip = gzipSync(raw, { level: 9 });
    }
    cache.set(file, entry);
    return entry;
  };
  const find = (address) => {
    const relative = normalize(decodeURIComponent(address.split('?')[0])).replace(/^([/\\])+/, '');
    let file = resolve(folder, relative);
    if (file !== folder && !file.startsWith(folder + sep)) return null;
    if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html');
    return existsSync(file) ? file : null;
  };

  let sent = 0;
  const asked = [];
  const waiting = [];
  /** Keeps one thing the server was asked for, and tells whoever waits for it. */
  const keep = (one) => {
    asked.push(one);
    for (const waits of waiting.filter(({ matches }) => matches(one.path))) {
      waiting.splice(waiting.indexOf(waits), 1);
      waits.resolve({ ...one });
    }
  };
  const server = createServer((request, response) => {
    const path = decodeURIComponent((request.url ?? '/').split('?')[0]);
    if (refuse(path)) {
      keep({ path, answer: 'refused' });
      request.socket.destroy();
      return;
    }
    const file = find(request.url ?? '/');
    if (!file) {
      keep({ path, answer: 'not found' });
      response.writeHead(404).end('not found');
      return;
    }
    const entry = load(file);
    const accepts = String(request.headers['accept-encoding'] ?? '');
    const headers = { 'Content-Type': entry.type, 'Cache-Control': 'public, max-age=3600', Vary: 'Accept-Encoding' };
    let body = entry.raw;
    if (entry.br && /\bbr\b/.test(accepts)) {
      body = entry.br;
      headers['Content-Encoding'] = 'br';
    } else if (entry.gzip && /\bgzip\b/.test(accepts)) {
      body = entry.gzip;
      headers['Content-Encoding'] = 'gzip';
    }
    headers['Content-Length'] = body.length;
    sent += body.length;
    keep({ path, answer: 'sent', bytes: body.length });
    response.writeHead(200, headers).end(body);
  });
  const port = await new Promise((ready) => server.listen(0, '127.0.0.1', () => ready(server.address().port)));
  return {
    url: `http://127.0.0.1:${port}/`,
    /** The bytes of every file sent so far, as they went over the wire: compressed. */
    sent: () => sent,
    /**
     * Every path asked for so far, in order, with how it was answered: sent, not found, refused.
     * What was sent has its bytes as they went over the wire.
     */
    asked: () => asked.map((one) => ({ ...one })),
    /**
     * Resolves with the first thing the server was or will be asked for whose path matches. A test
     * waits for this moment instead of for a time.
     */
    whenAsked: (matches) => {
      const already = asked.find((one) => matches(one.path));
      if (already) return Promise.resolve({ ...already });
      return new Promise((resolve) => waiting.push({ matches, resolve }));
    },
    close: () => new Promise((closed) => server.close(closed)),
  };
}
