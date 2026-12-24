// What the interface is given in the desktop app. `#platform` resolves to this file or to
// `platform.web.ts` when the interface is built, so neither build carries the other's code.

import type { Bridge } from './bridge';
import { reportThroughTauri, TauriBridge } from './tauri';

export const createBridge = (): Bridge => new TauriBridge();

/** The clock of the harness's steps: milliseconds since 1970, as the shell's own marks are. */
export const clock = (): number => Date.now();

export const reportToHarness = reportThroughTauri;
