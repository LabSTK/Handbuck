import { type Bridge, readResponse } from './bridge';
import type { Request, Response } from './messages';

interface Answer {
  id: number;
  response: string;
}

/**
 * The `Bridge` in a browser: messages to the core as WebAssembly in a worker, so that the
 * page's own thread stays free for drawing and typing.
 */
export class WorkerBridge implements Bridge {
  private readonly worker: Worker;
  private readonly waiting = new Map<number, (response: Response) => void>();
  private nextId = 1;

  constructor() {
    this.worker = new Worker(new URL('./core.worker.ts', import.meta.url), { type: 'module' });
    this.worker.addEventListener('message', (event: MessageEvent<Answer>) => {
      const resolve = this.waiting.get(event.data.id);
      this.waiting.delete(event.data.id);
      resolve?.(readResponse(event.data.response));
    });
  }

  request(request: Request): Promise<Response> {
    const id = this.nextId++;
    return new Promise((resolve) => {
      this.waiting.set(id, resolve);
      this.worker.postMessage({ id, request: JSON.stringify(request) });
    });
  }
}
