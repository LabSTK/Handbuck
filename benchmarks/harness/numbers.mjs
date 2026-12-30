// The arithmetic of the benchmarks: what a set of runs is summarised as, what a new number is
// compared with, and when it counts as worse. Kept free of files and clocks so that it can be
// tested. `benchmarks/README.md` says the same in words.

/** A number of milliseconds with this many digits after the point. */
const rounded = (value, digits) => Math.round(value * 10 ** digits) / 10 ** digits;

/**
 * The summary of one measure over several runs. The spread is what "noise" means for it: the
 * highest run minus the lowest after the slowest and the fastest tenth of the runs are left out,
 * so that one slow run of ten cannot widen it. `left_out` says how many runs that was at each
 * end; with fewer than ten runs it is none.
 *
 * A summary is rounded to a tenth of a millisecond, which is fine for a step of hundreds of
 * milliseconds. The measures of the core are fractions of one, so they are summarised with the
 * three digits their program prints, and the summary then says so in `digits`.
 */
export function summarise(values, digits = 1) {
  const round = (value) => rounded(value, digits);
  const sorted = values.filter((value) => typeof value === 'number' && Number.isFinite(value)).sort((a, b) => a - b);
  if (sorted.length === 0) return null;
  const middle = sorted.length / 2;
  const median = sorted.length % 2 === 1 ? sorted[Math.floor(middle)] : (sorted[middle - 1] + sorted[middle]) / 2;
  const leftOut = Math.floor(sorted.length / 10);
  const kept = sorted.slice(leftOut, sorted.length - leftOut);
  return {
    runs: sorted.length,
    median: round(median),
    min: round(sorted[0]),
    max: round(sorted[sorted.length - 1]),
    spread: round(kept[kept.length - 1] - kept[0]),
    left_out: leftOut,
    ...(digits === 1 ? {} : { digits }),
  };
}

/** One step of the rounding a summary was made with: a tenth, unless it names its digits. */
const stepOf = (summary) => 10 ** -(summary.digits ?? 1);

/**
 * The noise between two summaries: the larger of their spreads, and never less than one step of
 * the rounding of either. A median of 0.749 ms is recorded as 0.7 when it is rounded to a tenth,
 * and 0.751 as 0.8: what the rounding may have hidden cannot be told from a slowdown.
 */
function noiseBetween(first, second) {
  return Math.max(first.spread, second.spread, stepOf(first), stepOf(second));
}

const medianOf = (value) => (typeof value === 'number' ? value : value.median);

/**
 * What a measure is compared with: the record that holds the lowest number for it on this
 * machine, as `{ version, value }`. Only the last record would let a slow drift pass from one
 * version to the next.
 *
 * A worse number stands only when the owner accepts it. A record says so by naming the measure
 * in its `accepted` list; the comparison then starts again at that record, and earlier ones are
 * no longer looked at for that measure.
 */
export function baseline(records, name) {
  let lowest;
  for (const record of records) {
    const value = record.measures?.[name];
    if (value === undefined || value === null) continue;
    const startsAgain = record.accepted?.includes(name) === true;
    if (lowest === undefined || startsAgain || medianOf(value) < medianOf(lowest.value)) {
      lowest = { version: record.version, value };
    }
  }
  return lowest;
}

/**
 * Compares a measure with its record. Lower is better for every measure. "Worse" means worse by
 * more than the noise: the new median is above the recorded one by more than the larger of the
 * two spreads, and by more than one step of the rounding of either. A summary without `left_out`
 * was made when one slow run could still widen the spread without limit (0.1.0), so its spread
 * is not used.
 */
export function compare(recorded, current) {
  if (!recorded || !current) return { verdict: 'no record' };
  const noise = noiseBetween(recorded.left_out === undefined ? { ...recorded, spread: 0 } : recorded, current);
  const change = rounded(current.median - recorded.median, 3);
  return { verdict: change > noise ? 'worse' : 'within the noise', change, noise };
}

/** Whether two runs of the same benchmark agree: their medians differ by no more than the noise. */
export function agree(first, second) {
  return Math.abs(first.median - second.median) <= noiseBetween(first, second);
}

/** A measure against its budget. A miss is reported; it does not fail a check by itself. */
export function againstBudget(value, budget) {
  if (budget === undefined) return 'no budget';
  return value <= budget ? 'within' : 'over';
}

const show = (value) =>
  typeof value === 'number'
    ? `${value.toLocaleString('en-US')} bytes`
    : `${value.median} ms (${value.min} to ${value.max}, spread ${value.spread}, ${value.runs} runs)`;

const signed = (value) => value.toLocaleString('en-US', { signDisplay: 'always' });

/**
 * What is said of every measure, and which times got worse. A time is compared with the lowest
 * record (`baseline`). A size is only set beside the last record: what a version adds in bytes
 * is stated, and held by its budget.
 */
export function judge(measures, records, budgets) {
  const lines = [];
  const worse = [];
  const last = records.at(-1);
  for (const [name, value] of Object.entries(measures)) {
    const notes = [];
    const budget = budgets[name];
    if (budget !== undefined) {
      notes.push(`${againstBudget(medianOf(value), budget)} the budget of ${budget.toLocaleString('en-US')}`);
    }
    if (typeof value === 'number') {
      const before = last?.measures?.[name];
      if (typeof before === 'number') notes.push(`${signed(value - before)} bytes since ${last.version}`);
    } else {
      const lowest = baseline(records, name);
      if (lowest) {
        const { verdict, change, noise } = compare(lowest.value, value);
        notes.push(`${verdict} against the lowest record, ${lowest.version} (${signed(change)} ms, noise ${noise} ms)`);
        if (verdict === 'worse') worse.push(name);
      }
    }
    lines.push(`  ${name.padEnd(34)} ${show(value)}${notes.length ? `  [${notes.join('; ')}]` : ''}`);
  }
  return { lines, worse };
}

/**
 * Why the numbers of a run may not be recorded; empty when they may. A worse number is recorded
 * only when it was accepted by name, and nothing is accepted that is not worse: an acceptance
 * makes the comparison start again, so one given for nothing would loosen it for nothing.
 */
export function whyNotRecord(worse, accepted) {
  return [
    ...worse
      .filter((name) => !accepted.includes(name))
      .map((name) => `${name} got worse by more than the noise and was not accepted`),
    ...accepted
      .filter((name) => !worse.includes(name))
      .map((name) => `${name} did not get worse, so there is nothing to accept for it`),
  ];
}
