// What the worker that holds the core sends back for one question. Kept apart from the worker's
// script, which loads the WebAssembly, so that it can be tested on a stand-in for the core.

/** The core as the worker holds it: the two functions of the WebAssembly. */
export interface Core {
  handle_request(request: string): string;
  conformance_produce(kind: string, input: Uint8Array): Uint8Array | undefined;
}

/** What the page sends the worker. */
export interface Question {
  id: number;
  request?: string;
  /** One conformance case, from the script that runs the cases in Chrome. */
  conformance?: { kind: string; input: Uint8Array };
}

/**
 * The message that answers a question: the core's own text, or the core's bytes for a case.
 *
 * A core that stops while it answers gives no answer. It stops when it runs into something it
 * cannot go on from, such as a sum that does not fit its number: the builds that ship check the
 * core's arithmetic. The call into the WebAssembly then throws, and the page is told so with
 * `{ id, stopped: true }`. Without that, the request would wait for ever.
 */
export function answerOf({ id, request, conformance }: Question, core: Core): Record<string, unknown> {
  try {
    if (conformance) return { id, output: core.conformance_produce(conformance.kind, conformance.input) ?? null };
    return { id, response: core.handle_request(request ?? '') };
  } catch {
    return { id, stopped: true };
  }
}
