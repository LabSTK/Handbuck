import { type Bridge, CoreUnreachable } from './bridge';
import type { Request, Response } from './messages';

/**
 * A `Bridge` with scripted answers, for tests of the interface. Without a script it answers as
 * the core does, so it passes the same contract as the real ones. A test can also say that the
 * core cannot be reached.
 */
export class FakeBridge implements Bridge {
  /** Every request made, in order, for a test to look at. */
  readonly requests: Request[] = [];
  private readonly scripted = new Map<string, Response>();
  private unreachable = false;

  constructor(private readonly version: string) {}

  /** From now on, answer every request of this type with this response. */
  answer(type: Request['type'], response: Response): void {
    this.scripted.set(type, response);
  }

  /** From now on, reject every request: the core cannot be reached. */
  coreCannotBeReached(): void {
    this.unreachable = true;
  }

  async request(request: Request): Promise<Response> {
    this.requests.push(request);
    if (this.unreachable) throw new CoreUnreachable('scripted');
    const scripted = this.scripted.get(request.type);
    if (scripted) return structuredClone(scripted);
    // Read as the core reads it: a type or a field the core does not know is a bad request.
    const fields = Object.keys(request);
    if (request.type === 'about' && fields.length === 1) {
      return { type: 'about', version: this.version };
    }
    return { type: 'error', code: 'bad_request' };
  }
}
