// The `Bridge`: how the interface reaches the core. It is one of the two seams of Handbuck, an
// interface with three implementations that all pass one contract (`contract.ts`):
//
//   TauriBridge   in the desktop app, through Tauri to the core linked natively
//   WorkerBridge  in a browser, to the core as WebAssembly in a worker
//   FakeBridge    scripted answers, for tests of the interface
//
// The interface never learns which one it has. The format of the messages is specified in
// `docs/spec/bridge.md`; their types are generated from the Rust ones (`messages.ts`).

import type { Request, Response } from './messages';

export interface Bridge {
  /**
   * Asks the core one thing. The promise resolves with the core's answer, which may be an error.
   * It is rejected, with `CoreUnreachable`, when the core cannot be reached at all.
   */
  request(request: Request): Promise<Response>;
}

/**
 * Why a request got no answer: the core could not be reached. It is not a response, because the
 * core never wrote one. `reason` is a code for a developer; what a person reads comes from the
 * catalogue of messages.
 */
export class CoreUnreachable extends Error {
  constructor(
    readonly reason:
      | 'worker_failed'
      | 'core_did_not_start'
      | 'core_stopped'
      | 'unreadable_answer'
      | 'shell_call_failed'
      /** A test said so, through `FakeBridge`. */
      | 'scripted',
  ) {
    super(`the core cannot be reached: ${reason}`);
    this.name = 'CoreUnreachable';
  }
}

/**
 * Both real implementations hand the core a request as JSON and get JSON back, so the core alone
 * decides how a message is read. This is the one place the interface reads that JSON.
 */
export function readResponse(json: string): Response {
  return JSON.parse(json) as Response;
}
