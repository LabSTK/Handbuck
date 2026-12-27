import { expect, test } from 'vitest';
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
