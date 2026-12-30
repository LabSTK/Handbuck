import { type Bridge, CoreUnreachable, readResponse } from './bridge';
import type { Request, Response } from './messages';

/**
 * What `WorkerBridge` needs of the worker that holds the core: the browser's `Worker`, or a
 * stand-in in a test.
 */
export interface CoreWorker {
  postMessage(message: unknown): void;
  addEventListener(type: 'message' | 'error' | 'messageerror', listener: (event: { data?: unknown }) => void): void;
}

interface Waiting {
  resolve: (response: Response) => void;
  reject: (why: CoreUnreachable) => void;
}

/**
 * The `Bridge` in a browser: messages to the core as WebAssembly in a worker, so that the
 * page's own thread stays free for drawing and typing.
 *
 * The worker is sent `{ id, request }` and answers `{ id, response }`, both with JSON text. When
 * it reports an error, says that the WebAssembly did not start (`{ failed: true }`) or that the
 * core stopped while it answered (`{ stopped: true }`), or sends anything else, the core cannot
 * be reached: every request that waits is rejected, and every later one at once. What a core
 * that stopped still holds is not trusted.
 */
export class WorkerBridge implements Bridge {
  private readonly waiting = new Map<number, Waiting>();
  private nextId = 1;
  private unreachable: CoreUnreachable | undefined;

  constructor(private readonly worker: CoreWorker) {
    worker.addEventListener('message', (event) => this.read(event.data));
    worker.addEventListener('error', () => this.fail('worker_failed'));
    worker.addEventListener('messageerror', () => this.fail('unreadable_answer'));
  }

  request(request: Request): Promise<Response> {
    if (this.unreachable) return Promise.reject(this.unreachable);
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.waiting.set(id, { resolve, reject });
      this.worker.postMessage({ id, request: JSON.stringify(request) });
    });
  }

  private read(message: unknown): void {
    if (this.unreachable) return;
    const answer = this.answerIn(message);
    if (typeof answer === 'string') {
      this.fail(answer as CoreUnreachable['reason']);
      return;
    }
    this.waiting.delete(answer.id);
    answer.waiting.resolve(answer.response);
  }

  /** The answer a message of the worker carries, with the request that waits for it, or why it is none. */
  private answerIn(
    message: unknown,
  ):
    | { id: number; waiting: Waiting; response: Response }
    | 'core_did_not_start'
    | 'core_stopped'
    | 'unreadable_answer' {
    const said = typeof message === 'object' && message !== null ? (message as Record<string, unknown>) : {};
    if (said.failed === true) return 'core_did_not_start';
    if (said.stopped === true) return 'core_stopped';
    const waiting = typeof said.id === 'number' ? this.waiting.get(said.id) : undefined;
    if (typeof said.id !== 'number' || !waiting || typeof said.response !== 'string') return 'unreadable_answer';
    try {
      return { id: said.id, waiting, response: readResponse(said.response) };
    } catch {
      return 'unreadable_answer';
    }
  }

  private fail(reason: CoreUnreachable['reason']): void {
    this.unreachable ??= new CoreUnreachable(reason);
    for (const { reject } of this.waiting.values()) reject(this.unreachable);
    this.waiting.clear();
  }
}
