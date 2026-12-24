// Drives the Chrome that is installed on this machine. No browser is downloaded.

import { chromium } from 'playwright-core';

export function launchChrome({ headless = true } = {}) {
  return chromium.launch({ channel: process.platform === 'win32' ? 'msedge' : 'chrome', headless });
}

/**
 * Loads the built page as the harness, waits for its report and returns it with what the
 * browser saw: every request the page made, and the bytes that came over the wire.
 * The page is left open for the caller, who closes the context.
 */
export async function loadPage(context, url, { task = null, network = null } = {}) {
  const page = await context.newPage();
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.addInitScript(
    (settings) => {
      window.__handbuckHarness = settings;
    },
    { task },
  );
  const session = await context.newCDPSession(page);
  await session.send('Network.enable');
  if (network) await session.send('Network.emulateNetworkConditions', network);
  let transferred = 0;
  session.on('Network.loadingFinished', (event) => {
    transferred += event.encodedDataLength;
  });
  const requests = [];
  context.on('request', (request) => requests.push(request.url()));
  const errors = [];
  page.on('pageerror', (error) => errors.push(String(error.message)));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });

  await page.goto(url, { waitUntil: 'commit' });
  try {
    await page.waitForFunction(() => window.__handbuckReport !== undefined, null, { timeout: 30000 });
  } catch (error) {
    throw new Error(`the page did not report: ${String(error.message).split('\n')[0]} ${errors.join('; ')}`);
  }
  const report = await page.evaluate(() => window.__handbuckReport);
  return { ...report, requests, transferred, errors, page };
}

/** A connection of 20 Mbps down with 20 ms of delay, the "first visit" of the budgets. */
export const TWENTY_MEGABITS = {
  offline: false,
  latency: 20,
  downloadThroughput: (20 * 1e6) / 8,
  uploadThroughput: (5 * 1e6) / 8,
};
