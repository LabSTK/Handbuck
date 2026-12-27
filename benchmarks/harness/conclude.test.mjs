import assert from 'node:assert/strict';
import { test } from 'node:test';
import { conclude } from './conclude.mjs';

const shell = (median) => ({ runs: 20, median, min: median - 20, max: median + 20, spread: 36, left_out: 2 });
const records = [{ date: '2026-12-24', version: '0.1.0', commit: 'aaaaaaa', measures: { 'app.shell': shell(402) } }];
const stamp = { date: '2026-12-28', version: '0.1.1', commit: 'bbbbbbb' };
const plain = { record: false, twice: false, accept: [] };
const said = (conclusion) => conclusion.say.join('\n');

// Protects speed gate 2: a run that is no worse passes, and with `--record` its numbers are kept.
test('a run that is no worse passes and can be recorded', () => {
  const measures = { 'app.shell': shell(410) };
  const without = conclude({ measures, records, budgets: {}, options: plain, stamp });
  assert.equal(without.failed, false);
  assert.equal(without.record, undefined);
  const kept = conclude({ measures, records, budgets: {}, options: { ...plain, record: true }, stamp });
  assert.equal(kept.failed, false);
  assert.deepEqual(kept.record, { ...stamp, measures });
});

// Protects speed gate 2: on a machine with no record there is nothing to be worse than.
test('the first run on a machine passes and says there is no record', () => {
  const conclusion = conclude({
    measures: { 'app.shell': shell(900) },
    records: [],
    budgets: {},
    options: plain,
    stamp,
  });
  assert.equal(conclusion.failed, false);
  assert.match(said(conclusion), /no earlier record for this machine/);
});

// Protects speed gate 2 (finding 7 of the review of 0.1.0, and the owner's answer of 2026-12-27):
// a worse number fails the command, with `--record` too, and is then not recorded.
test('a worse number fails the command and is not recorded', () => {
  const measures = { 'app.shell': shell(470) };
  const without = conclude({ measures, records, budgets: {}, options: plain, stamp });
  assert.equal(without.failed, true);
  assert.match(said(without), /Worse by more than the noise than the lowest record: app\.shell\./);
  const refused = conclude({ measures, records, budgets: {}, options: { ...plain, record: true }, stamp });
  assert.equal(refused.failed, true);
  assert.equal(refused.record, undefined);
  assert.match(
    said(refused),
    /Nothing was recorded:\n {2}app\.shell got worse by more than the noise and was not accepted/,
  );
});

// Protects speed gate 2 (the owner's answer of 2026-12-27): a worse number that the owner accepted
// is recorded, and the record names the measure.
test('an accepted worse number is recorded with its measure named', () => {
  const measures = { 'app.shell': shell(470) };
  const options = { record: true, twice: false, accept: ['app.shell'] };
  const conclusion = conclude({ measures, records, budgets: {}, options, stamp });
  assert.equal(conclusion.failed, false);
  assert.deepEqual(conclusion.record, { ...stamp, accepted: ['app.shell'], measures });
});

// Protects the acceptance of P00: two runs that do not agree within the spread fail the command.
test('two runs that do not agree fail the command', () => {
  const options = { ...plain, twice: true };
  const agreeing = conclude({
    measures: { 'app.shell': shell(400) },
    second: { 'app.shell': shell(410) },
    records,
    budgets: {},
    options,
    stamp,
  });
  assert.equal(agreeing.failed, false);
  assert.match(said(agreeing), /The two runs agree within the spread for every step\./);
  const apart = conclude({
    measures: { 'app.shell': shell(400) },
    second: { 'app.shell': shell(440) },
    records,
    budgets: {},
    options,
    stamp,
  });
  assert.equal(apart.failed, true);
  assert.match(said(apart), /do not agree within the spread for: app\.shell/);
});
