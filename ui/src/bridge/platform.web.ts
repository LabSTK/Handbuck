// What the interface is given in a browser. See `platform.app.ts`.

import type { Bridge } from './bridge';
import { WorkerBridge } from './worker';

/** The core as WebAssembly, in a worker of its own. */
export const createBridge = (): Bridge =>
  new WorkerBridge(new Worker(new URL('./core.worker.ts', import.meta.url), { type: 'module' }));

/** The clock of the harness's steps: milliseconds since the page started to load. */
export const clock = (): number => performance.now();

/** In a browser the script that drives the page reads the report from the page itself. */
export function reportToHarness(marks: Record<string, number>, info: unknown): void {
  window.__handbuckReport = { steps: marks, info };
}
