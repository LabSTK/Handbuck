// The benchmarks of the core: reads what the measuring program
// (`crates/handbuck-core/examples/measure.rs`) printed. Kept free of programs and files so
// that it can be tested.

import { summarise } from './numbers.mjs';

/** The digits after the point that the measuring program prints, and a summary of its runs keeps. */
const DIGITS = 3;

/**
 * The measures in the output of the measuring program: one line of JSON for each,
 * `{ "measure": "core.parse.document", "runs": [1.234, 1.198] }`, with every run in
 * milliseconds. The output of several starts of the program may follow each other: the runs of
 * one measure are then summarised together, so that the spread also holds what one start
 * differs from the next by.
 */
export function readCoreReport(output) {
  const runs = {};
  for (const line of output.split('\n')) {
    if (line.trim() === '') continue;
    let one;
    try {
      one = JSON.parse(line);
    } catch {
      one = null;
    }
    const measured = typeof one?.measure === 'string' && Array.isArray(one.runs) && summarise(one.runs) !== null;
    if (!measured) throw new Error(`the measuring program printed a line that is not a measure: ${line}`);
    runs[one.measure] = [...(runs[one.measure] ?? []), ...one.runs];
  }
  if (Object.keys(runs).length === 0) throw new Error('the measuring program printed no measure');
  return Object.fromEntries(Object.entries(runs).map(([measure, all]) => [measure, summarise(all, DIGITS)]));
}
