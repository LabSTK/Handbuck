import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readCoreReport } from './core.mjs';

// Protects the benchmarks of the core: each line the measuring program prints becomes one
// measure, summarised like every other, with the three digits the program prints (finding 7 of
// the review of 0.1.2).
test('the lines of the measuring program become measures', () => {
  const measures = readCoreReport(
    '{"measure":"core.parse.document","runs":[1.234,1.011,1.402]}\n{"measure":"core.edit.document","runs":[2,2]}\n',
  );
  assert.deepEqual(Object.keys(measures), ['core.parse.document', 'core.edit.document']);
  assert.deepEqual(measures['core.parse.document'], {
    runs: 3,
    median: 1.234,
    min: 1.011,
    max: 1.402,
    spread: 0.391,
    left_out: 0,
    digits: 3,
  });
});

// Protects speed gate 2 (finding 7 of the review of 0.1.2): one start of the measuring program
// differs from the next by more than its runs differ among themselves. The runs of several
// starts are therefore summarised together, so that the spread holds that difference too.
test('the runs of several starts of the measuring program are summarised together', () => {
  const start = (runs) => `{"measure":"core.edit.document","runs":[${runs}]}\n`;
  const measures = readCoreReport(start([0.71, 0.72, 0.71]) + start([0.78, 0.79, 0.78]) + start([0.75, 0.74, 0.75]));
  assert.deepEqual(measures['core.edit.document'], {
    runs: 9,
    median: 0.75,
    min: 0.71,
    max: 0.79,
    spread: 0.08,
    left_out: 0,
    digits: 3,
  });
});

// Protects the benchmarks of the core: output that is not what the program prints is an error,
// not a benchmark that passes with nothing measured.
test('output that holds no measure is an error', () => {
  assert.throws(() => readCoreReport(''), /printed no measure/);
  assert.throws(() => readCoreReport('error: could not compile\n'), /not a measure/);
  assert.throws(() => readCoreReport('{"measure":"core.parse.document","runs":[]}\n'), /not a measure/);
  assert.throws(() => readCoreReport('{"runs":[1]}\n'), /not a measure/);
});
