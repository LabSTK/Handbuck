// The page's side of the benchmark harness and of the tests that drive the built app and page.
// It is part of the debug build only; the release build holds none of it. In the debug build
// this file is loaded only when the harness started the page (`main.ts`); a normal start never
// fetches it. The protocol is in `benchmarks/README.md`.

import type { Bridge } from './bridge/bridge';

export interface HarnessSettings {
  /**
   * What to do before reporting. "contract" runs the `Bridge` contract. "policy" tries what the
   * content security policy must refuse.
   */
  task: string | null;
}

declare global {
  /**
   * Whether this is the debug build, which holds the measuring code. Written into the interface
   * when it is built (`vite.config.ts`); `false` in the release build.
   */
  const __HANDBUCK_MEASURED__: boolean;

  interface Window {
    __handbuckHarness?: HarnessSettings;
    __handbuckReport?: { steps: Record<string, number>; info: unknown };
    __handbuckInlineScriptRan?: boolean;
  }
}

/**
 * Tries an inline script and a connection to another origin, and says what became of each.
 * The address is this machine's own discard port, so nothing leaves the machine even if the
 * policy were missing.
 */
async function tryWhatThePolicyRefuses(): Promise<Record<string, unknown>> {
  const script = document.createElement('script');
  script.textContent = 'window.__handbuckInlineScriptRan = true;';
  document.head.append(script);
  script.remove();

  let outsideConnection = 'made';
  try {
    await fetch('http://127.0.0.1:9/handbuck-policy-probe', { mode: 'no-cors' });
  } catch {
    outsideConnection = 'failed';
  }
  // The policy's events are delivered after the attempts; one turn of the event loop is enough.
  await new Promise((resolve) => setTimeout(resolve, 0));
  return {
    inline_script_ran: window.__handbuckInlineScriptRan === true,
    outside_connection: outsideConnection,
  };
}

export async function reportWhenDone(
  settings: HarnessSettings,
  bridge: Bridge,
  steps: Promise<Record<string, number>>,
  version: Promise<string>,
  refusedByThePolicy: string[],
  report: (marks: Record<string, number>, info: unknown) => void,
): Promise<void> {
  const info: Record<string, unknown> = {};
  const marks = await steps;
  if (settings.task === 'contract') {
    const { runBridgeContract } = await import('./bridge/contract');
    info.contract = await runBridgeContract(bridge, { version: await version });
  }
  if (settings.task === 'policy') {
    info.policy = await tryWhatThePolicyRefuses();
  }
  // What was on screen, so that a step reached with an empty window is noticed.
  info.version_shown = document.querySelector('[data-role="version"]')?.textContent ?? null;
  // Everything the page loaded, for the test that it calls nothing but itself.
  info.resources = performance.getEntriesByType('resource').map((entry) => entry.name);
  info.origin = window.location.origin;
  // What the content security policy refused since the page started. Empty in a normal run:
  // the page tried nothing it may not do.
  info.refused_by_the_policy = refusedByThePolicy;
  report(marks, info);
}
