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
  /** Asks the core one thing. The promise resolves with the core's answer, which may be an error. */
  request(request: Request): Promise<Response>;
}

/**
 * Both real implementations hand the core a request as JSON and get JSON back, so the core alone
 * decides how a message is read. This is the one place the interface reads that JSON.
 */
export function readResponse(json: string): Response {
  return JSON.parse(json) as Response;
}
