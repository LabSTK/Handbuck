// The worker that holds the core in a browser. The WebAssembly starts loading as soon as the
// worker does; a request that arrives earlier waits for it.

import init, { conformance_produce, handle_request } from './wasm/handbuck_wasm.js';

// Whether the WebAssembly started. It does not when it cannot be loaded or is not what this
// script was built with.
const started = init().then(
  () => true,
  () => false,
);

interface Question {
  id: number;
  request?: string;
  /** One conformance case, from the script that runs the cases in Chrome. */
  conformance?: { kind: string; input: Uint8Array };
}

// Without the WebAssembly there is no core to ask. The page is told at once, and again for every
// question, so that no request waits for ever (`worker.ts`).
void started.then((core) => {
  if (!core) self.postMessage({ failed: true });
});

self.addEventListener('message', async (event: MessageEvent<Question>) => {
  const { id, request, conformance } = event.data;
  if (!(await started)) {
    self.postMessage({ id, failed: true });
  } else if (conformance) {
    self.postMessage({ id, output: conformance_produce(conformance.kind, conformance.input) ?? null });
  } else {
    self.postMessage({ id, response: handle_request(request ?? '') });
  }
});
