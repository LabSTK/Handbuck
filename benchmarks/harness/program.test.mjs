import assert from 'node:assert/strict';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { runProgram } from './program.mjs';

const standIn = join(dirname(fileURLToPath(import.meta.url)), 'stand-in-program.mjs');

// Protects the harness: it reads the report of a program that follows the protocol.
test('the harness reads the report of a program', async () => {
  const report = await runProgram(process.execPath, [standIn], { task: 'contract' });
  assert.equal(report.version, '0.0.0');
  assert.equal(report.info.task, 'contract');
  assert.equal(report.steps.main, 1);
  // The program counts its steps from the moment the harness says it was started. Without that
  // moment the step is not a number at all (finding 9 of the review of 0.1.0: the range below
  // alone let that through).
  assert.equal(typeof report.steps.window, 'number', 'the program was not told when it was started');
  assert.ok(report.steps.window >= 0 && report.steps.window < 10000, String(report.steps.window));
});

// Protects the harness: a program that leaves without a report is an error, not an empty result.
test('a program that reports nothing is an error', async () => {
  await assert.rejects(runProgram(process.execPath, [standIn, 'silent']), /left without a report/);
});

// Protects the harness: a program that cannot be started is an error that says so.
test('a program that cannot be started is an error', async () => {
  await assert.rejects(runProgram(join(dirname(standIn), 'no-such-program')), /ENOENT/);
});
