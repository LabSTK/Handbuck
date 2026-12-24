// The arithmetic of the benchmarks: what a set of runs is summarised as, and when a number counts
// as worse than an earlier one. Kept free of files and clocks so that it can be tested.

/** The summary of one measure over several runs. The spread is what "noise" means for it. */
export function summarise(values) {
  const sorted = values.filter((value) => typeof value === 'number' && Number.isFinite(value)).sort((a, b) => a - b);
  if (sorted.length === 0) return null;
  const middle = sorted.length / 2;
  const median = sorted.length % 2 === 1 ? sorted[Math.floor(middle)] : (sorted[middle - 1] + sorted[middle]) / 2;
  const round = (value) => Math.round(value * 10) / 10;
  const min = sorted[0];
  const max = sorted[sorted.length - 1];
  return { runs: sorted.length, median: round(median), min: round(min), max: round(max), spread: round(max - min) };
}

/**
 * Compares a measure with its last record from the same machine. Lower is better for every
 * measure. "Worse" means worse by more than the noise: the new median is above the recorded
 * median by more than the larger of the two spreads.
 */
export function compare(recorded, current) {
  if (!recorded || !current) return { verdict: 'no record' };
  const noise = Math.max(recorded.spread, current.spread);
  const change = Math.round((current.median - recorded.median) * 10) / 10;
  return { verdict: change > noise ? 'worse' : 'within the noise', change, noise };
}

/** Whether two runs of the same benchmark agree: their medians differ by no more than the spread. */
export function agree(first, second) {
  return Math.abs(first.median - second.median) <= Math.max(first.spread, second.spread);
}

/** A measure against its budget. A miss is reported; it does not fail a check by itself. */
export function againstBudget(value, budget) {
  if (budget === undefined) return 'no budget';
  return value <= budget ? 'within' : 'over';
}
