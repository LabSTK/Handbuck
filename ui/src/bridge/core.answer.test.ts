import { expect, test } from 'vitest';
import { answerOf, type Core } from './core.answer';

/** A stand-in for the core as the worker holds it. */
const core = (parts: Partial<Core> = {}): Core => ({
  handle_request: (request) => `{"asked":${request}}`,
  conformance_produce: (kind, input) => (kind === 'known' ? input : undefined),
  ...parts,
});

/** What a core does that cannot go on: the WebAssembly stops, and the call into it throws. */
const stops = (): never => {
  throw new WebAssembly.RuntimeError('unreachable');
};

// Protects the Bridge specification: the worker answers a request with the core's own text, and a
// conformance case with the core's bytes, or with null for a kind the core does not know.
test('the worker answers with what the core gives', () => {
  expect(answerOf({ id: 3, request: '{"type":"about"}' }, core())).toEqual({
    id: 3,
    response: '{"asked":{"type":"about"}}',
  });
  const input = new Uint8Array([1, 2, 3]);
  expect(answerOf({ id: 4, conformance: { kind: 'known', input } }, core())).toEqual({ id: 4, output: input });
  expect(answerOf({ id: 5, conformance: { kind: 'unknown', input } }, core())).toEqual({ id: 5, output: null });
});

// Protects T2 and the Bridge specification (the owner's decision of 2026-12-30): the core checks
// its arithmetic in the builds that ship, and stops on a sum that does not fit its number. A core
// that stops while it answers gives no answer. The worker says so, with the number of the
// request, so that the page is told and no request waits for ever.
test('the worker says that the core stopped while it answered', () => {
  expect(answerOf({ id: 7, request: '{"type":"about"}' }, core({ handle_request: stops }))).toEqual({
    id: 7,
    stopped: true,
  });
  const conformance = { kind: 'edit', input: new Uint8Array([1]) };
  expect(answerOf({ id: 8, conformance }, core({ conformance_produce: stops }))).toEqual({ id: 8, stopped: true });
});
