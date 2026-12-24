// The only file of the interface that may import Tauri. `cargo xtask check` fails on an import
// of Tauri anywhere outside `src/bridge/`, which is what keeps the shell replaceable.

import { invoke } from '@tauri-apps/api/core';
import { type Bridge, readResponse } from './bridge';
import type { Request, Response } from './messages';

/** The `Bridge` in the desktop app: Tauri's messages to the core linked natively. */
export class TauriBridge implements Bridge {
  async request(request: Request): Promise<Response> {
    return readResponse(await invoke<string>('bridge_request', { request: JSON.stringify(request) }));
  }
}

/** Hands the harness's report to the shell, which writes it to the file the harness named. */
export function reportThroughTauri(marks: Record<string, number>, info: unknown): void {
  void invoke('harness_report', { marks, info });
}
