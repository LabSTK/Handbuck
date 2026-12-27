// T7 and T13: the built page and the built desktop app make no request to anywhere but
// themselves, and their content security policy refuses an inline script and a connection to
// another origin. This test opens the app's window.

import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { launchChrome, loadPage } from '../../benchmarks/harness/chrome.mjs';
import { builtApp, requireBuilt, root, webBuild } from '../../benchmarks/harness/places.mjs';
import { runProgram } from '../../benchmarks/harness/program.mjs';
import { serve } from '../../benchmarks/harness/server.mjs';

// What the page of the desktop app may load from: its own files and its channel to the shell.
// The second pair is how the same two are addressed on Windows.
const THE_APP_ITSELF = ['tauri://localhost', 'ipc://localhost', 'http://tauri.localhost', 'http://ipc.localhost'];

// Whether the attempt to connect failed is not asked: it is made to a port of this machine where
// nothing listens, so it fails with a policy and without one. What shows the policy at work is
// what the policy itself reported, and for the page also that the attempt was never a request.
function assertPolicyRefused(info) {
  assert.equal(info.policy.inline_script_ran, false, 'an inline script ran');
  const refused = info.refused_by_the_policy.map((entry) => entry.split(' ')[0]);
  assert.ok(refused.includes('script-src-elem'), JSON.stringify(info.refused_by_the_policy));
  assert.ok(refused.includes('connect-src'), JSON.stringify(info.refused_by_the_policy));
}

// Protects T13: the page calls nothing but the place it was loaded from.
test('the built page makes no request to anywhere but itself', async () => {
  const server = await serve(requireBuilt(webBuild));
  const browser = await launchChrome();
  try {
    const context = await browser.newContext();
    const report = await loadPage(context, server.url);
    assert.ok(report.requests.length >= 4, `too few requests to be the whole page: ${report.requests}`);
    assert.deepEqual(
      report.requests.filter((address) => !address.startsWith(server.url)),
      [],
    );
    assert.deepEqual(report.info.refused_by_the_policy, []);
  } finally {
    await browser.close();
    await server.close();
  }
});

// Protects T6: the page's policy refuses an inline script and another origin.
test('the policy of the built page refuses an inline script and another origin', async () => {
  const server = await serve(requireBuilt(webBuild));
  const browser = await launchChrome();
  try {
    const context = await browser.newContext();
    const report = await loadPage(context, server.url, { task: 'policy' });
    assertPolicyRefused(report.info);
    // The attempt itself is the one request that names another place, and it never left.
    const elsewhere = report.requests.filter((address) => !address.startsWith(server.url));
    assert.deepEqual(elsewhere, []);
  } finally {
    await browser.close();
    await server.close();
  }
});

// Protects T7: the page in the desktop app loads nothing but its own files. The system's web
// view lists no resource it loaded from the app itself, so the proof has three parts: the page
// lives at the app's own address; in a normal run its policy had nothing to refuse, and the
// next test shows the policy does refuse; and what the web view does list is nowhere else.
// For the native side, layer rule 4 of `cargo xtask check` holds that the app links none of the
// network clients it names and that the shell's own source names no network interface.
test('the built desktop app loads nothing but itself', async () => {
  const report = await runProgram(requireBuilt(builtApp().program));
  assert.ok(THE_APP_ITSELF.includes(report.info.origin), report.info.origin);
  assert.deepEqual(report.info.refused_by_the_policy, []);
  const elsewhere = report.info.resources.filter(
    (address) => !THE_APP_ITSELF.some((origin) => address.startsWith(`${origin}/`)),
  );
  assert.deepEqual(elsewhere, []);
});

// Protects T6: the app's policy refuses an inline script and another origin.
test('the policy of the built desktop app refuses an inline script and another origin', async () => {
  const report = await runProgram(requireBuilt(builtApp().program), [], { task: 'policy' });
  assertPolicyRefused(report.info);
});

/** The directives of a policy written as one line. */
const directives = (policy) =>
  Object.fromEntries(
    policy
      .split(';')
      .map((part) => part.trim().split(/\s+/))
      .filter(([name]) => name)
      .map(([name, ...values]) => [name, values]),
  );

function assertPolicyIsStrict(policy, allowed) {
  assert.deepEqual(policy['default-src'], ["'none'"]);
  for (const [name, values] of Object.entries(policy)) {
    for (const value of values) {
      assert.ok(allowed.includes(value), `${name} allows ${value}`);
    }
  }
}

// Protects T6: neither policy, as written, allows an inline script or names an origin.
test('the two policies allow no inline script and no origin but their own', () => {
  const page = readFileSync(join(requireBuilt(webBuild), 'index.html'), 'utf8');
  const written = /http-equiv="Content-Security-Policy" content="([^"]+)"/.exec(page)?.[1];
  assert.ok(written, 'the built page has no content security policy');
  assertPolicyIsStrict(directives(written), ["'none'", "'self'", "'wasm-unsafe-eval'"]);

  const configuration = JSON.parse(readFileSync(join(root, 'app', 'src-tauri', 'tauri.conf.json'), 'utf8'));
  const app = Object.fromEntries(
    Object.entries(configuration.app.security.csp).map(([name, value]) => [name, value.split(/\s+/)]),
  );
  assertPolicyIsStrict(app, ["'none'", "'self'", 'ipc:', 'http://ipc.localhost']);
});

// Protects T6: no file of either build carries a script inside the HTML.
test('the built HTML holds no inline script', () => {
  for (const folder of [webBuild, join(root, 'ui', 'dist-app')]) {
    for (const name of readdirSync(requireBuilt(folder)).filter((file) => file.endsWith('.html'))) {
      const html = readFileSync(join(folder, name), 'utf8');
      for (const [tag] of html.matchAll(/<script\b[^>]*>/g)) {
        assert.match(tag, /\ssrc="/, `${name} has a script without a file: ${tag}`);
      }
      assert.doesNotMatch(html, /\son[a-z]+\s*=/i, `${name} has an event handler in the HTML`);
    }
  }
});
