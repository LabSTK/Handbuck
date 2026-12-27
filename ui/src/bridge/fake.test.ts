import { expect, test } from 'vitest';
import { CoreUnreachable } from './bridge';
import { runBridgeContract } from './contract';
import { FakeBridge } from './fake';

// Protects the `Bridge` contract for FakeBridge, so that a test of the interface on the fake
// says something about the real ones.
test('FakeBridge passes the Bridge contract', async () => {
  const results = await runBridgeContract(new FakeBridge('1.2.3'), { version: '1.2.3' });
  expect(results.filter((result) => !result.passed)).toEqual([]);
  expect(results.length).toBeGreaterThan(0);
});

// Protects tests of the interface: a scripted answer is given, and the requests are recorded.
test('FakeBridge gives a scripted answer and records what was asked', async () => {
  const bridge = new FakeBridge('1.2.3');
  bridge.answer('about', { type: 'error', code: 'bad_request' });
  expect(await bridge.request({ type: 'about' })).toEqual({ type: 'error', code: 'bad_request' });
  expect(bridge.requests).toEqual([{ type: 'about' }]);
});

// Protects tests of the interface (finding 4 of the review of 0.1.0): a test can say that the core
// cannot be reached, and every request is then rejected as the real bridges reject it.
test('FakeBridge rejects every request once the core cannot be reached', async () => {
  const bridge = new FakeBridge('1.2.3');
  expect(await bridge.request({ type: 'about' })).toEqual({ type: 'about', version: '1.2.3' });
  bridge.coreCannotBeReached();
  await expect(bridge.request({ type: 'about' })).rejects.toBeInstanceOf(CoreUnreachable);
  await expect(bridge.request({ type: 'about' })).rejects.toMatchObject({ reason: 'scripted' });
  expect(bridge.requests.length).toBe(3);
});
