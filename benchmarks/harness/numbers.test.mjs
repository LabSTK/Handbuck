import assert from 'node:assert/strict';
import { test } from 'node:test';
import { againstBudget, agree, compare, summarise } from './numbers.mjs';

// Protects the benchmarks: the summary of a set of runs, with its spread.
test('a set of runs is summarised by its median and its spread', () => {
  assert.deepEqual(summarise([120, 100, 110]), { runs: 3, median: 110, min: 100, max: 120, spread: 20 });
  assert.deepEqual(summarise([100, 110, 120, 140]), { runs: 4, median: 115, min: 100, max: 140, spread: 40 });
  assert.equal(summarise([]), null);
  assert.equal(summarise([Number.NaN, undefined]), null);
});

// Protects speed gate 2: a number is worse only when it is worse by more than the noise.
test('worse means worse by more than the noise', () => {
  const recorded = { runs: 10, median: 100, min: 95, max: 105, spread: 10 };
  assert.equal(compare(recorded, { ...recorded, median: 109 }).verdict, 'within the noise');
  assert.equal(compare(recorded, { ...recorded, median: 111 }).verdict, 'worse');
  assert.equal(compare(recorded, { ...recorded, median: 50 }).verdict, 'within the noise');
  assert.equal(compare(recorded, { ...recorded, median: 115, spread: 20 }).verdict, 'within the noise');
  assert.equal(compare(undefined, recorded).verdict, 'no record');
});

// Protects the acceptance of P00: two runs of a benchmark agree within the stated spread.
test('two runs agree when their medians are within the spread', () => {
  const first = { median: 100, spread: 10 };
  assert.equal(agree(first, { median: 108, spread: 4 }), true);
  assert.equal(agree(first, { median: 120, spread: 4 }), false);
});

// Protects the budgets: a miss is told apart from a pass.
test('a measure is within or over its budget', () => {
  assert.equal(againstBudget(140, 150), 'within');
  assert.equal(againstBudget(151, 150), 'over');
  assert.equal(againstBudget(151, undefined), 'no budget');
});
