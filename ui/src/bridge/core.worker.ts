// The worker that holds the core in a browser. The WebAssembly starts loading as soon as the
// worker does; a request that arrives earlier waits for it.

import init, { conformance_produce, handle_request } from './wasm/handbuck_wasm.js';

const ready = init();

interface Question {
  id: number;
  request?: string;
  /** One conformance case, from the script that runs the cases in Chrome. */
  conformance?: { kind: string; input: Uint8Array };
}

self.addEventListener('message', async (event: MessageEvent<Question>) => {
  await ready;
  const { id, request, conformance } = event.data;
  if (conformance) {
    self.postMessage({ id, output: conformance_produce(conformance.kind, conformance.input) ?? null });
  } else {
    self.postMessage({ id, response: handle_request(request ?? '') });
  }
});
