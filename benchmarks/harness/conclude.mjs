// What a run of the benchmark ends with: what is said, whether the command fails, and the record
// to keep, if any. Kept free of files, clocks and windows so that it can be tested.

import { agree, frameAllowedFor, judge, whyNotRecord } from './numbers.mjs';

/**
 * `measures` are the numbers of the run, `second` those of a second run when `--twice` was given,
 * `records` what this machine has recorded so far, and `stamp` the date, version and commit a new
 * record carries.
 */
export function conclude({ measures, second, records, budgets, options, stamp }) {
  const { lines, worse } = judge(measures, records, budgets);
  const say = ['', ...lines];
  if (records.length === 0) say.push('', 'There is no earlier record for this machine to compare with.');
  if (worse.length > 0) say.push('', `Worse by more than the noise than the lowest record: ${worse.join(', ')}.`);

  if (second) {
    say.push('', 'the second run', '', ...judge(second, records, budgets).lines);
    const apart = Object.entries(measures)
      .filter(([name, value]) => typeof value !== 'number' && !agree(value, second[name], frameAllowedFor(name)))
      .map(([name]) => name);
    if (apart.length > 0) {
      say.push('', `The two runs do not agree within the spread for: ${apart.join(', ')}`);
      return { say, failed: true };
    }
    say.push('', 'The two runs agree within the spread for every step.');
  }

  if (!options.record) return { say, failed: worse.length > 0 };

  const problems = whyNotRecord(worse, options.accept);
  if (problems.length > 0) {
    say.push('', 'Nothing was recorded:', ...problems.map((problem) => `  ${problem}`));
    say.push('A worse number is recorded only when the owner accepts it: --record --accept <measure>.');
    return { say, failed: true };
  }
  // `accepted` names the measures for which the owner accepted a worse number. Their comparison
  // starts again at this record.
  const accepted = options.accept.length > 0 ? { accepted: options.accept } : {};
  return { say, failed: false, record: { ...stamp, ...accepted, measures } };
}
