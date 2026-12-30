import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  againstBudget,
  agree,
  baseline,
  compare,
  FRAME,
  frameAllowedFor,
  judge,
  summarise,
  whyNotRecord,
} from './numbers.mjs';

// Protects the benchmarks: the summary of a set of runs, with its spread.
test('a set of runs is summarised by its median and its spread', () => {
  assert.deepEqual(summarise([120, 100, 110]), { runs: 3, median: 110, min: 100, max: 120, spread: 20, left_out: 0 });
  assert.deepEqual(summarise([100, 110, 120, 140]), {
    runs: 4,
    median: 115,
    min: 100,
    max: 140,
    spread: 40,
    left_out: 0,
  });
  // From ten runs on, the slowest and the fastest tenth are left out of the spread, and only of it.
  const twenty = Array.from({ length: 20 }, (_, run) => 100 + run);
  assert.deepEqual(summarise(twenty), { runs: 20, median: 109.5, min: 100, max: 119, spread: 15, left_out: 2 });
  assert.equal(summarise([]), null);
  assert.equal(summarise([Number.NaN, undefined]), null);
});

// Protects speed gate 2: a number is worse only when it is worse by more than the noise.
test('worse means worse by more than the noise', () => {
  const recorded = { runs: 10, median: 100, min: 95, max: 105, spread: 10, left_out: 1 };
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

// Protects speed gate 2 (finding 7 of the review of 0.1.0): one slow run of ten does not widen
// the spread, so it cannot hide a later slowdown. The runs are those of 0.1.0's first visit of
// the page, where one visit of ten took 299 ms.
test('one slow run does not make a slowdown count as noise', () => {
  const recorded = summarise([72.2, 75, 78, 80, 83, 85, 86, 88, 90, 299.3]);
  assert.equal(recorded.median, 84);
  assert.equal(recorded.max, 299.3);
  assert.ok(recorded.spread < 20, `the spread is ${recorded.spread}`);
  const twiceAsSlow = summarise([150, 152, 155, 158, 160, 160, 162, 165, 168, 170]);
  assert.equal(compare(recorded, twiceAsSlow).verdict, 'worse');
});

// Protects speed gate 2 (finding 7 of the review of 0.1.2): a difference smaller than the
// rounding of a record is no slowdown. The record of 0.1.2 holds one keystroke in the core as
// 0.7 ms with a spread of 0, both rounded to a tenth; fifty runs around 0.78 ms that differ by a
// few thousandths were "worse by more than the noise" on about every second run.
test('the noise is never less than one step of the rounding', () => {
  const of012 = { runs: 50, median: 0.7, min: 0.7, max: 0.8, spread: 0, left_out: 5 };
  const runs = Array.from({ length: 50 }, (_, run) => 0.776 + (run % 9) * 0.001);
  const now = summarise(runs, 3);
  assert.deepEqual(now, { runs: 50, median: 0.78, min: 0.776, max: 0.784, spread: 0.007, left_out: 5, digits: 3 });
  assert.deepEqual(compare(of012, now), { verdict: 'within the noise', change: 0.08, noise: 0.1 });
  // A keystroke that takes a third longer is still found.
  const slower = summarise(
    runs.map((run) => run + 0.25),
    3,
  );
  assert.equal(compare(of012, slower).verdict, 'worse');
  // Two runs agree by the same rule.
  assert.equal(agree(of012, now), true);
  assert.equal(agree(of012, slower), false);
});

// Protects speed gate 2 (finding 7 of the review of 0.1.2): the measures of the core are kept with
// the three digits the measuring program prints, so that a tenth of a millisecond more in a step
// of 0.7 ms is seen and is not rounded away. Between two such records the noise is their spread.
test('a measure of the core keeps the digits it was measured with', () => {
  assert.deepEqual(summarise([0.7812, 0.7794, 0.7801], 3), {
    runs: 3,
    median: 0.78,
    min: 0.779,
    max: 0.781,
    spread: 0.002,
    left_out: 0,
    digits: 3,
  });
  // The steps of the app and of the page stay as they were: tenths, and no word about digits.
  assert.deepEqual(summarise([0.7812, 0.7794, 0.7801]), {
    runs: 3,
    median: 0.8,
    min: 0.8,
    max: 0.8,
    spread: 0,
    left_out: 0,
  });
  const recorded = { runs: 250, median: 0.752, min: 0.7, max: 0.9, spread: 0.06, left_out: 25, digits: 3 };
  assert.deepEqual(compare(recorded, { ...recorded, median: 0.81, spread: 0.05 }), {
    verdict: 'within the noise',
    change: 0.058,
    noise: 0.06,
  });
  assert.equal(compare(recorded, { ...recorded, median: 0.83, spread: 0.05 }).verdict, 'worse');
  // With no spread at all, the noise is one step of the finer rounding.
  const still = { ...recorded, spread: 0 };
  assert.equal(compare(still, { ...still, median: 0.753 }).verdict, 'within the noise');
  assert.equal(compare(still, { ...still, median: 0.754 }).verdict, 'worse');
});

const visits = (median, spread) => ({ runs: 10, median, min: median - 5, max: median + 9, spread, left_out: 1 });

// Protects speed gate 2 (the owner's answer of 2026-12-30): a step of the page that waits for a
// frame of the screen may land one frame later without being called a slowdown. The page's own
// first line runs 3 ms before a frame is due; a visit makes that frame or lands on the next one,
// 16.7 ms later, and the spread of ten visits does not hold such a step. The numbers are the
// lowest records and the first `slow-check` of 0.1.3, which failed on these four steps although
// the page had not changed.
test('a step of the page that waits for a frame may move by one frame', () => {
  assert.equal(FRAME, 16.7);
  const records = [
    {
      version: '0.1.2',
      measures: {
        'page.first-visit.script': visits(13.3, 3.6),
        'page.first-visit.shell': visits(34.2, 6.5),
        'page.first-visit.version': visits(67, 6.7),
        'page.first-visit-20mbps.shell': visits(79.2, 7.8),
        'page.first-visit-20mbps.version': visits(146.1, 8.3),
      },
    },
  ];
  const aFrameLate = {
    'page.first-visit.script': visits(13.1, 4.9),
    'page.first-visit.shell': visits(53.9, 6.2),
    'page.first-visit.version': visits(80.4, 7.5),
    'page.first-visit-20mbps.shell': visits(96.7, 6.1),
    'page.first-visit-20mbps.version': visits(167.4, 6.4),
  };
  const { lines, worse } = judge(aFrameLate, records, {});
  assert.deepEqual(worse, []);
  // The noise of such a step is its spread and one frame on top, and the line says so.
  assert.match(lines[1], /page\.first-visit\.shell .*within the noise .*\(\+19\.7 ms, noise 23\.2 ms\)/);
  assert.match(lines[0], /page\.first-visit\.script .*\(-0\.2 ms, noise 4\.9 ms\)/);

  // Two frames late is a slowdown.
  const twoFramesLate = { ...aFrameLate, 'page.first-visit.shell': visits(70, 6.2) };
  assert.deepEqual(judge(twoFramesLate, records, {}).worse, ['page.first-visit.shell']);
  // The page's first line waits for no frame: the same 19.7 ms there are a slowdown.
  const slowerScript = { ...aFrameLate, 'page.first-visit.script': visits(33, 4.9) };
  assert.deepEqual(judge(slowerScript, records, {}).worse, ['page.first-visit.script']);
});

// Protects speed gate 2 (the owner's answer of 2026-12-30): the frame is allowed for the steps of
// the page in Chrome that wait for one, and for nothing else. The owner was asked about those.
test('one frame is allowed for the painted steps of the page and for no other measure', () => {
  for (const name of [
    'page.first-visit.shell',
    'page.first-visit.version',
    'page.first-visit-20mbps.shell',
    'page.first-visit-20mbps.version',
    'page.repeat-visit.version',
  ]) {
    assert.equal(frameAllowedFor(name), 16.7, name);
  }
  for (const name of [
    'page.first-visit.script',
    'page.download.bytes',
    'page.files.bytes',
    'app.shell',
    'app.version',
    'app.window',
    'core.keystroke.document-20k',
    'core.parse.document',
  ]) {
    assert.equal(frameAllowedFor(name), 0, name);
  }
  const recorded = visits(403.5, 11);
  assert.equal(compare(recorded, visits(423, 11)).verdict, 'worse');
  assert.deepEqual(compare(recorded, visits(423, 11), FRAME), {
    verdict: 'within the noise',
    change: 19.5,
    noise: 27.7,
  });
  // Two runs agree by the same rule.
  assert.equal(agree(recorded, visits(423, 11)), false);
  assert.equal(agree(recorded, visits(423, 11), FRAME), true);
});

const shell = (median) => ({ runs: 20, median, min: median - 20, max: median + 20, spread: 36, left_out: 2 });

// Protects speed gate 2 (finding 7 of the review of 0.1.0, and the owner's answer of 2026-12-27):
// a measure is compared with the lowest median recorded for it on the machine, so a drift of 30 ms
// in each of three versions is found at the second step, not never.
test('a slow drift is worse against the lowest record', () => {
  const records = [];
  const verdicts = [];
  for (const [version, median] of [
    ['0.1.0', 402],
    ['0.1.1', 432],
    ['0.1.2', 462],
    ['0.1.3', 492],
  ]) {
    const current = shell(median);
    const { verdict } = compare(baseline(records, 'app.shell')?.value, current);
    verdicts.push(verdict);
    records.push({ version, measures: { 'app.shell': current } });
  }
  assert.deepEqual(verdicts, ['no record', 'within the noise', 'worse', 'worse']);
  assert.equal(baseline(records, 'app.shell').version, '0.1.0');
  assert.equal(baseline(records, 'page.first-visit.shell'), undefined);
});

// Protects speed gate 2 (finding 7 of the review of 0.1.0): the record of 0.1.0 was summarised
// when one slow run could still widen the spread, and its runs were not kept. Its spread of
// 227 ms is not used, so it hides nothing.
test('the spread of a record made before 0.1.1 is not used', () => {
  const of010 = { runs: 10, median: 84, min: 72.2, max: 299.3, spread: 227.1 };
  const now = { runs: 10, median: 160, min: 150, max: 170, spread: 13, left_out: 1 };
  assert.deepEqual(compare(of010, now), { verdict: 'worse', change: 76, noise: 13 });
  assert.equal(compare(of010, { ...now, median: 95 }).verdict, 'within the noise');
});

// Protects speed gate 2 (the owner's answer of 2026-12-27): a worse number stands only when the
// owner accepts it. The record that names the measure as accepted is where its comparison starts
// again; other measures of that record are compared as before.
test('an accepted number is where the comparison starts again', () => {
  const records = [
    { version: '0.1.0', measures: { 'app.shell': shell(402), 'app.version': shell(436) } },
    { version: '0.1.1', measures: { 'app.shell': shell(400), 'app.version': shell(440) } },
    { version: '0.1.2', accepted: ['app.shell'], measures: { 'app.shell': shell(470), 'app.version': shell(441) } },
    { version: '0.1.3', measures: { 'app.shell': shell(465), 'app.version': shell(439) } },
  ];
  assert.equal(baseline(records.slice(0, 2), 'app.shell').version, '0.1.1');
  assert.equal(baseline(records.slice(0, 3), 'app.shell').version, '0.1.2');
  assert.equal(baseline(records, 'app.shell').version, '0.1.3');
  assert.equal(baseline(records, 'app.version').version, '0.1.0');
  assert.equal(compare(baseline(records, 'app.shell').value, shell(480)).verdict, 'within the noise');
  assert.equal(compare(baseline(records, 'app.shell').value, shell(505)).verdict, 'worse');
});

// Protects speed gate 2: what the benchmark says of a run. A time is held to the lowest record;
// a size is set beside the last record and held by its budget, never called worse.
test('a run is judged measure by measure', () => {
  const records = [
    { version: '0.1.0', measures: { 'app.shell': shell(402), 'app.window': shell(222), 'app.bytes': 3_000_000 } },
    { version: '0.1.1', measures: { 'app.shell': shell(430), 'app.window': shell(221), 'app.bytes': 3_100_000 } },
  ];
  const run = { 'app.shell': shell(460), 'app.window': shell(230), 'app.bytes': 3_500_000, 'app.new': shell(5) };
  const { lines, worse } = judge(run, records, { 'app.shell': 450, 'app.bytes': 15_728_640 });
  assert.deepEqual(worse, ['app.shell']);
  assert.match(
    lines[0],
    /app\.shell .*over the budget of 450; worse against the lowest record, 0\.1\.0 \(\+58 ms, noise 36 ms\)/,
  );
  assert.match(
    lines[1],
    /app\.window .*\[within the noise against the lowest record, 0\.1\.1 \(\+9 ms, noise 36 ms\)\]/,
  );
  assert.match(
    lines[2],
    /app\.bytes +3,500,000 bytes {2}\[within the budget of 15,728,640; \+400,000 bytes since 0\.1\.1\]/,
  );
  assert.doesNotMatch(lines[3], /\[/);
  assert.deepEqual(judge(run, [], {}).worse, []);
});

// Protects speed gate 2 (the owner's answer of 2026-12-27): a worse number is recorded only when
// it was accepted by name, and nothing is accepted that is not worse.
test('a worse number is recorded only when it was accepted', () => {
  assert.deepEqual(whyNotRecord([], []), []);
  assert.deepEqual(whyNotRecord(['app.shell'], ['app.shell']), []);
  assert.deepEqual(whyNotRecord(['app.shell', 'app.version'], ['app.version']), [
    'app.shell got worse by more than the noise and was not accepted',
  ]);
  assert.deepEqual(whyNotRecord([], ['app.shell']), [
    'app.shell did not get worse, so there is nothing to accept for it',
  ]);
});
