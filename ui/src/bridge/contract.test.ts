import { expect, test } from 'vitest';
import type { Bridge } from './bridge';
import { notPlainData, runBridgeContract } from './contract';
import { FakeBridge } from './fake';
import type { Request, Response } from './messages';

const VERSION = '1.2.3';
const about: Response = { type: 'about', version: VERSION };
const typeOf = (request: Request): string => request.type;

/** A response that reads the same as JSON but is an object of a class, with a method. */
class AnswerOfAClass {
  readonly type = 'about';
  readonly version: string;
  constructor(version: string) {
    this.version = version;
  }
  describe(): string {
    return this.version;
  }
}

/** Answers two requests made at the same time with each other's answers. One alone is answered rightly. */
class MixesUpAnswers implements Bridge {
  private readonly core = new FakeBridge(VERSION);
  private waiting: Array<{ request: Request; resolve: (response: Response) => void }> = [];

  request(request: Request): Promise<Response> {
    return new Promise((resolve) => {
      this.waiting.push({ request, resolve });
      if (this.waiting.length === 1) queueMicrotask(() => void this.answerAll());
    });
  }

  private async answerAll(): Promise<void> {
    const asked = this.waiting;
    this.waiting = [];
    const answers = await Promise.all(asked.map(({ request }) => this.core.request(request)));
    asked.forEach(({ resolve }, index) => {
      const neighbour = index % 2 === 0 ? index + 1 : index - 1;
      resolve(answers[neighbour] ?? (answers[index] as Response));
    });
  }
}

/** A bridge that is right except where `wrong` answers in its place. */
function wrongWhere(wrong: (request: Request) => Response | undefined): Bridge {
  const core = new FakeBridge(VERSION);
  return { request: async (request) => wrong(request) ?? core.request(request) };
}

// One bridge for each check of the contract, wrong in the one way that check is there to find,
// with the checks it must fail.
const wrongBridges: Array<[string, Bridge, string[]]> = [
  ['reports another version than the core', new FakeBridge('9.9.9'), ['about returns the version of the core']],
  [
    'answers a request of an unknown type',
    wrongWhere((request) => (typeOf(request) === 'no_such_request' ? about : undefined)),
    [
      'a request of an unknown type is answered with the code bad_request',
      // The forty requests of this check hold twenty of an unknown type.
      'requests made at the same time each get their own answer',
    ],
  ],
  [
    'ignores a field the core does not know',
    wrongWhere((request) => (request.type === 'about' ? about : undefined)),
    ['a request with a field the core does not know is answered with the code bad_request'],
  ],
  [
    'mixes up the answers of requests made at the same time',
    new MixesUpAnswers(),
    ['requests made at the same time each get their own answer'],
  ],
  [
    'answers with an object of a class',
    wrongWhere((request) =>
      request.type === 'about' && Object.keys(request).length === 1 ? new AnswerOfAClass(VERSION) : undefined,
    ),
    ['a response is plain data'],
  ],
];

// Protects the `Bridge` contract itself (finding 9 of the review of 0.1.0): every one of its
// checks can fail, and fails on the bridge that is wrong in the way the check names.
test.each(wrongBridges)('the contract fails a bridge that %s', async (_wrong, bridge, mustFail) => {
  const results = await runBridgeContract(bridge, { version: VERSION });
  expect(results.filter((result) => !result.passed).map((result) => result.name)).toEqual(mustFail);
});

// Protects the contract itself: the list above has a wrong bridge for every check there is.
test('every check of the contract has a bridge that fails it', async () => {
  const checks = (await runBridgeContract(new FakeBridge(VERSION), { version: VERSION })).map((result) => result.name);
  const failed = new Set(wrongBridges.flatMap(([, , mustFail]) => mustFail));
  expect(checks.filter((check) => !failed.has(check))).toEqual([]);
});

// Protects check 5 of the contract (finding 9 of the review of 0.1.0): plain data is what JSON
// can carry and nothing else, so that a response is the same thing from every bridge.
test('plain data is what JSON can carry and nothing else', () => {
  for (const plain of [
    null,
    true,
    0,
    -1.5,
    '',
    'text',
    [],
    {},
    { type: 'about', list: [1, 'a', null, { deep: [] }] },
  ]) {
    expect(notPlainData(plain), JSON.stringify(plain)).toBeUndefined();
  }
  const notPlain: Array<[unknown, string]> = [
    [undefined, 'the response is undefined'],
    [{ at: new Date(0) }, 'at is an object of Date'],
    [{ seen: new Map() }, 'seen is an object of Map'],
    [new AnswerOfAClass(VERSION), 'the response is an object of AnswerOfAClass'],
    [{ run: () => 1 }, 'run is a function'],
    [{ list: [1, undefined] }, 'list[1] is undefined'],
    [{ missing: undefined }, 'missing is undefined'],
    [{ size: Number.NaN }, 'size is a number JSON cannot carry'],
    [{ size: Number.POSITIVE_INFINITY }, 'size is a number JSON cannot carry'],
    [{ id: 1n }, 'id is a bigint'],
    [{ deep: { mark: Symbol('x') } }, 'deep.mark is a symbol'],
  ];
  for (const [value, why] of notPlain) expect(notPlainData(value)).toBe(why);
});
