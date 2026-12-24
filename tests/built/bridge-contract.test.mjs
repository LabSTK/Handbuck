// The `Bridge` contract on the two implementations that reach a real core: `WorkerBridge` in
// the built page, in Chrome, and `TauriBridge` in the built desktop app. `FakeBridge` passes the
// same contract in `ui/src/bridge/fake.test.ts`. This test opens the app's window.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { launchChrome, loadPage } from '../../benchmarks/harness/chrome.mjs';
import { builtApp, requireBuilt, webBuild, workspaceVersion } from '../../benchmarks/harness/places.mjs';
import { runProgram } from '../../benchmarks/harness/program.mjs';
import { serve } from '../../benchmarks/harness/server.mjs';

function assertContractPassed(report) {
  const results = report.info.contract;
  assert.ok(Array.isArray(results) && results.length >= 5, `the contract did not run: ${JSON.stringify(report.info)}`);
  assert.deepEqual(
    results.filter((result) => !result.passed),
    [],
  );
  // The acceptance of P00: the window, and the page, show the version read from the core.
  assert.equal(report.info.version_shown, `Version ${workspaceVersion()}`);
}

// Protects the Bridge contract for WorkerBridge, and the acceptance of P00 for the page.
test('WorkerBridge passes the Bridge contract in the built page, with the core in a worker', async () => {
  const server = await serve(requireBuilt(webBuild));
  const browser = await launchChrome();
  try {
    const context = await browser.newContext();
    const report = await loadPage(context, server.url, { task: 'contract' });
    assertContractPassed(report);
    assert.ok(
      report.requests.some((address) => /core\.worker-.*\.js$/.test(address)),
      'the core was not loaded as a worker',
    );
    const workers = report.page.workers().length;
    assert.equal(workers, 1, 'the page has no worker holding the core');
  } finally {
    await browser.close();
    await server.close();
  }
});

// Protects the Bridge contract for TauriBridge, and the acceptance of P00 for the app.
test('TauriBridge passes the Bridge contract in the built desktop app', async () => {
  const report = await runProgram(requireBuilt(builtApp().program), [], { task: 'contract' });
  assert.equal(report.version, workspaceVersion());
  assertContractPassed(report);
});
