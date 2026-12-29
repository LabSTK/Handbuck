import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readCoreReport } from './core.mjs';

// Protects the benchmarks of the core: each line the measuring program prints becomes one
// measure, summarised like every other.
test('the lines of the measuring program become measures', () => {
  const measures = readCoreReport(
    '{"measure":"core.parse.document","runs":[1.2,1.0,1.4]}\n{"measure":"core.edit.document","runs":[2,2]}\n',
  );
  assert.deepEqual(Object.keys(measures), ['core.parse.document', 'core.edit.document']);
  assert.deepEqual(measures['core.parse.document'], {
    runs: 3,
    median: 1.2,
    min: 1,
    max: 1.4,
    spread: 0.4,
    left_out: 0,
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
