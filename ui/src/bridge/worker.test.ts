import { expect, test } from 'vitest';
import { CoreUnreachable } from './bridge';
import type { Response } from './messages';
import { type CoreWorker, WorkerBridge } from './worker';

/** A stand-in for the worker that holds the core: it keeps what it was sent, and a test speaks for it. */
class StandInWorker implements CoreWorker {
  readonly sent: Array<{ id: number; request: string }> = [];
  private readonly listeners = new Map<string, Array<(event: { data?: unknown }) => void>>();

  postMessage(message: unknown): void {
    this.sent.push(message as { id: number; request: string });
  }

  addEventListener(type: string, listener: (event: { data?: unknown }) => void): void {
    this.listeners.set(type, [...(this.listeners.get(type) ?? []), listener]);
  }

  /** The worker sends a message, or reports an error. */
  says(type: 'message' | 'error' | 'messageerror', data?: unknown): void {
    for (const listener of this.listeners.get(type) ?? []) listener({ data });
  }

  answers(id: number, response: Response): void {
    this.says('message', { id, response: JSON.stringify(response) });
  }
}

const about = (version: string): Response => ({ type: 'about', version });

// Protects the Bridge specification: a request goes to the worker as JSON text with a number, and
// the answer with that number is the answer to it, whatever the order the answers come in.
test('WorkerBridge gives each request the answer that carries its number', async () => {
  const worker = new StandInWorker();
  const bridge = new WorkerBridge(worker);
  const first = bridge.request({ type: 'about' });
  const second = bridge.request({ type: 'about' });
  expect(worker.sent.map((message) => message.request)).toEqual(['{"type":"about"}', '{"type":"about"}']);
  const [one, two] = worker.sent.map((message) => message.id);
  expect(one).not.toBe(two);
  worker.answers(two as number, about('2.0.0'));
  worker.answers(one as number, about('1.0.0'));
  expect(await first).toEqual(about('1.0.0'));
  expect(await second).toEqual(about('2.0.0'));
});

// The ways the core in a worker cannot be reached, each with what the worker does then.
const failures: Array<[string, (worker: StandInWorker) => void, string]> = [
  [
    // The owner's decision of 2026-12-30: the core stops on a sum that does not fit its number.
    'the worker says the core stopped while it answered',
    (worker) => worker.says('message', { id: worker.sent[0]?.id, stopped: true }),
    'core_stopped',
  ],
  ['the worker reports an error', (worker) => worker.says('error'), 'worker_failed'],
  [
    'the worker says the WebAssembly did not start',
    (worker) => worker.says('message', { failed: true }),
    'core_did_not_start',
  ],
  ['the worker sends a message that cannot be read', (worker) => worker.says('messageerror'), 'unreadable_answer'],
  ['the worker sends something that is no answer', (worker) => worker.says('message', 'ready'), 'unreadable_answer'],
  [
    'the worker answers with text that is not JSON',
    (worker) => worker.says('message', { id: worker.sent[0]?.id, response: '{"type":' }),
    'unreadable_answer',
  ],
  [
    'the worker answers a request nobody made',
    (worker) => worker.says('message', { id: 999, response: '{"type":"about","version":"1.0.0"}' }),
    'unreadable_answer',
  ],
];

// Protects the Bridge specification (finding 4 of the review of 0.1.0): when the core cannot be
// reached, every request that waits is rejected, and so is every later one, at once and without
// being sent. Before, such a request never ended.
test.each(failures)('WorkerBridge rejects every request when %s', async (_when, fail, reason) => {
  const worker = new StandInWorker();
  const bridge = new WorkerBridge(worker);
  const waiting = [bridge.request({ type: 'about' }), bridge.request({ type: 'about' })];
  fail(worker);
  for (const request of waiting) {
    await expect(request).rejects.toBeInstanceOf(CoreUnreachable);
    await expect(request).rejects.toMatchObject({ reason });
  }
  await expect(bridge.request({ type: 'about' })).rejects.toMatchObject({ reason });
  expect(worker.sent.length).toBe(2);
  // An answer that still arrives changes nothing.
  worker.answers(worker.sent[0]?.id as number, about('1.0.0'));
  await expect(bridge.request({ type: 'about' })).rejects.toBeInstanceOf(CoreUnreachable);
});
