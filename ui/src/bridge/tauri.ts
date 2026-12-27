// The only file of the interface that may import Tauri. `cargo xtask check` fails on an import
// of Tauri anywhere outside `src/bridge/`, which is what keeps the shell replaceable.

import { invoke } from '@tauri-apps/api/core';
import { type Bridge, CoreUnreachable, readResponse } from './bridge';
import type { Request, Response } from './messages';

/**
 * The `Bridge` in the desktop app: Tauri's messages to the core linked natively. When the call
 * to the shell fails, or what comes back cannot be read, the core cannot be reached.
 */
export class TauriBridge implements Bridge {
  async request(request: Request): Promise<Response> {
    let answer: string;
    try {
      answer = await invoke<string>('bridge_request', { request: JSON.stringify(request) });
    } catch {
      throw new CoreUnreachable('shell_call_failed');
    }
    try {
      return readResponse(answer);
    } catch {
      throw new CoreUnreachable('unreadable_answer');
    }
  }
}

/** Hands the harness's report to the shell, which writes it to the file the harness named. */
export function reportThroughTauri(marks: Record<string, number>, info: unknown): void {
  void invoke('harness_report', { marks, info });
}
