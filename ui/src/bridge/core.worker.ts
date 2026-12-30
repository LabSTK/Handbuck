// The worker that holds the core in a browser. The WebAssembly starts loading as soon as the
// worker does; a request that arrives earlier waits for it.

import { answerOf, type Question } from './core.answer';
import init, { conformance_produce, handle_request } from './wasm/handbuck_wasm.js';

// Whether the WebAssembly started. It does not when it cannot be loaded or is not what this
// script was built with.
const started = init().then(
  () => true,
  () => false,
);

// Without the WebAssembly there is no core to ask. The page is told at once, and again for every
// question, so that no request waits for ever (`worker.ts`).
void started.then((core) => {
  if (!core) self.postMessage({ failed: true });
});

self.addEventListener('message', async (event: MessageEvent<Question>) => {
  if (!(await started)) {
    self.postMessage({ id: event.data.id, failed: true });
  } else {
    self.postMessage(answerOf(event.data, { conformance_produce, handle_request }));
  }
});
