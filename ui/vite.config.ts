import { fileURLToPath } from 'node:url';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig, type Plugin } from 'vite';

// The policy of the page in a browser. The desktop app's is in `app/src-tauri/tauri.conf.json`,
// because Tauri adds its own entries there. `tests/built/policy.test.mjs` holds both to the same
// rules: no inline script, and no origin but the page's own.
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

// `--mode app` builds the interface for the desktop app, `--mode web` the page for a browser.
// HANDBUCK_UI_FRAMEWORK picks the framework the shell is built with while P00 measures both.
export default defineConfig(({ mode }) => {
  const target = mode === 'web' ? 'web' : 'app';
  const framework = process.env.HANDBUCK_UI_FRAMEWORK === 'preact' ? 'preact' : 'svelte';
  return {
    base: './',
    resolve: {
      alias: {
        '#platform': source(`./src/bridge/platform.${target}.ts`),
        '#shell': source(`./src/shell/${framework}/mount.${framework === 'preact' ? 'tsx' : 'ts'}`),
      },
    },
    oxc: { jsx: { runtime: 'automatic', importSource: 'preact' } },
    build: {
      outDir: process.env.HANDBUCK_UI_OUT ?? `dist-${target}`,
      emptyOutDir: true,
      target: 'es2023',
      // No inline script and no data: address, so the content security policy can forbid both.
      assetsInlineLimit: 0,
      modulePreload: { polyfill: false },
      reportCompressedSize: true,
    },
    worker: { format: 'es' },
    plugins: [...(framework === 'svelte' ? [svelte()] : []), ...(target === 'web' ? [contentSecurityPolicy()] : [])],
    test: { include: ['src/**/*.test.ts'] },
  };
});
