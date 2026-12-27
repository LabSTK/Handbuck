import { beforeEach, expect, test, vi } from 'vitest';
import { CoreUnreachable } from './bridge';
import { TauriBridge } from './tauri';

// A stand-in for Tauri's call to the shell. No shell runs in a test.
const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

beforeEach(() => invoke.mockReset());

// Protects the Bridge specification: the request goes to the command `bridge_request` as JSON
// text, and the text that comes back is read as the response.
test('TauriBridge hands the request to the shell as JSON text', async () => {
  invoke.mockResolvedValue('{"type":"about","version":"1.2.3"}');
  expect(await new TauriBridge().request({ type: 'about' })).toEqual({ type: 'about', version: '1.2.3' });
  expect(invoke).toHaveBeenCalledWith('bridge_request', { request: '{"type":"about"}' });
});

// Protects the Bridge specification (finding 4 of the review of 0.1.0): when the call to the
// shell fails, or what comes back cannot be read, the request is rejected as "the core cannot be
// reached", as it is in a browser.
test('TauriBridge rejects a request when the shell cannot be reached', async () => {
  invoke.mockRejectedValue(new Error('the command is not allowed'));
  const failed = new TauriBridge().request({ type: 'about' });
  await expect(failed).rejects.toBeInstanceOf(CoreUnreachable);
  await expect(failed).rejects.toMatchObject({ reason: 'shell_call_failed' });

  invoke.mockResolvedValue('not JSON');
  await expect(new TauriBridge().request({ type: 'about' })).rejects.toMatchObject({ reason: 'unreadable_answer' });
});
