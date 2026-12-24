// The contract of the `Bridge`: one set of checks that every implementation passes. It uses no
// test framework, because it runs in three places: under Vitest against `FakeBridge`, in Chrome
// against `WorkerBridge`, and inside the built desktop app against `TauriBridge`. A difference
// between implementations is fixed in the implementation, never excused here.

import type { Bridge } from './bridge';
import type { Request, Response } from './messages';

export interface ContractResult {
  name: string;
  passed: boolean;
  /** What was expected and what came, when the check did not pass. */
  detail?: string;
}

export interface ContractExpectations {
  /** The version the core behind this bridge must report. */
  version: string;
}

const BAD_REQUEST: Response = { type: 'error', code: 'bad_request' };

function same(actual: unknown, expected: unknown): string | undefined {
  const a = JSON.stringify(actual);
  const e = JSON.stringify(expected);
  return a === e ? undefined : `expected ${e}, got ${a}`;
}

/** A request the type system would refuse, as a broken or an older interface might send it. */
const malformed = (value: unknown) => value as Request;

export async function runBridgeContract(bridge: Bridge, expectations: ContractExpectations): Promise<ContractResult[]> {
  const checks: Array<[string, () => Promise<string | undefined>]> = [
    [
      'about returns the version of the core',
      async () => same(await bridge.request({ type: 'about' }), { type: 'about', version: expectations.version }),
    ],
    [
      'a request of an unknown type is answered with the code bad_request',
      async () => same(await bridge.request(malformed({ type: 'no_such_request' })), BAD_REQUEST),
    ],
    [
      'a request with a field the core does not know is answered with the code bad_request',
      async () => same(await bridge.request(malformed({ type: 'about', extra: 1 })), BAD_REQUEST),
    ],
    [
      'requests made at the same time each get their own answer',
      async () => {
        const about: Request = { type: 'about' };
        const requests = Array.from({ length: 40 }, (_, index) =>
          index % 2 === 0 ? about : malformed({ type: 'no_such_request' }),
        );
        const responses = await Promise.all(requests.map((request) => bridge.request(request)));
        const wrong = responses.findIndex((response, index) => response.type !== (index % 2 === 0 ? 'about' : 'error'));
        return wrong === -1 ? undefined : `answer ${wrong} was ${JSON.stringify(responses[wrong])}`;
      },
    ],
    [
      'a response is plain data',
      async () => {
        const response = await bridge.request({ type: 'about' });
        return same(structuredClone(response), JSON.parse(JSON.stringify(response)));
      },
    ],
  ];

  const results: ContractResult[] = [];
  for (const [name, check] of checks) {
    try {
      const detail = await check();
      results.push(detail === undefined ? { name, passed: true } : { name, passed: false, detail });
    } catch (error) {
      results.push({ name, passed: false, detail: `threw ${String(error)}` });
    }
  }
  return results;
}
