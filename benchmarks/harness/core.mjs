// The benchmarks of the core: reads what the measuring program
// (`crates/handbuck-core/examples/measure.rs`) printed. Kept free of programs and files so
// that it can be tested.

import { summarise } from './numbers.mjs';

/**
 * The measures in the output of the measuring program: one line of JSON for each,
 * `{ "measure": "core.parse.document", "runs": [1.2, 1.1] }`, with every run in milliseconds.
 */
export function readCoreReport(output) {
  const measures = {};
  for (const line of output.split('\n')) {
    if (line.trim() === '') continue;
    let one;
    try {
      one = JSON.parse(line);
    } catch {
      one = null;
    }
    const summary = typeof one?.measure === 'string' && Array.isArray(one.runs) ? summarise(one.runs) : null;
    if (summary === null) throw new Error(`the measuring program printed a line that is not a measure: ${line}`);
    measures[one.measure] = summary;
  }
  if (Object.keys(measures).length === 0) throw new Error('the measuring program printed no measure');
  return measures;
}
