import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig, type Plugin } from 'vite';

// The policy of the page in a browser. The desktop app's is in `app/src-tauri/tauri.conf.json`,
// because Tauri adds its own entries there. `tests/built/calls-nothing-but-itself.test.mjs` holds
// both to the same rules: no inline script, and no origin but the page's own.
const WEB_CONTENT_SECURITY_POLICY = [
  "default-src 'none'",
  // 'wasm-unsafe-eval' lets the page compile the core, which is WebAssembly. It allows no script.
  "script-src 'self' 'wasm-unsafe-eval'",
  "worker-src 'self'",
  "style-src 'self'",
  "img-src 'self'",
  "font-src 'self'",
  "connect-src 'self'",
  "base-uri 'none'",
  "form-action 'none'",
].join('; ');

function contentSecurityPolicy(): Plugin {
  return {
    name: 'handbuck-content-security-policy',
    transformIndexHtml: (html) =>
      html.replace(
        '<meta charset="utf-8" />',
        `<meta charset="utf-8" />\n    <meta http-equiv="Content-Security-Policy" content="${WEB_CONTENT_SECURITY_POLICY}" />`,
      ),
  };
}

const source = (path: string) => fileURLToPath(new URL(path, import.meta.url));

// The icon of the page in a browser: the app's own, as a file of the page. Without it a browser
// asks the place the page came from for `/favicon.ico`, which is not there. The desktop app shows
// no icon of a page, so its build holds none.
function pageIcon(): Plugin {
  return {
    name: 'handbuck-page-icon',
    transformIndexHtml: (html) =>
      html.replace('<title>', '<link rel="icon" type="image/png" href="./icon.png" />\n    <title>'),
    generateBundle() {
      this.emitFile({
        type: 'asset',
        fileName: 'icon.png',
        source: readFileSync(source('../app/src-tauri/icons/32x32.png')),
      });
    },
  };
}

// `--mode app` builds the interface for the desktop app, `--mode web` the page for a browser. Both
// are the debug build, with the code that reports to the benchmark harness and to the tests that
// drive the built app and page. `--mode app-release` and `--mode web-release` build the release
// build, into folders of their own: `__HANDBUCK_MEASURED__` is `false` there when the interface is
// built, so everything behind it is left out, and with it the harness's two files.
export default defineConfig(({ mode }) => {
  const target = mode.startsWith('web') ? 'web' : 'app';
  const release = mode.endsWith('-release');
  return {
    base: './',
    define: { __HANDBUCK_MEASURED__: JSON.stringify(!release) },
    resolve: {
      alias: {
        '#platform': source(`./src/bridge/platform.${target}.ts`),
      },
    },
    // The interface is written with Preact (docs/adr/0001-the-interface-is-written-with-preact.md).
    oxc: { jsx: { runtime: 'automatic', importSource: 'preact' } },
    build: {
      outDir: `dist-${target}${release ? '-release' : ''}`,
      emptyOutDir: true,
      target: 'es2023',
      // No inline script and no data: address, so the content security policy can forbid both.
      assetsInlineLimit: 0,
      modulePreload: { polyfill: false },
      reportCompressedSize: true,
    },
    worker: { format: 'es' },
    plugins: target === 'web' ? [contentSecurityPolicy(), pageIcon()] : [],
    test: { include: ['src/**/*.test.ts'] },
  };
});
