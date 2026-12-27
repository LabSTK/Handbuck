// The command line of the benchmark. Read before anything is measured, so that a mistake in it is
// said before a window is opened.

export const USAGE = 'usage: node benchmarks/run.mjs [--record [--accept <measure>]… | --twice]';

/**
 * `--record` keeps the numbers for this machine. `--accept <measure>` says that the owner accepts
 * a worse number for that measure; it may be given several times. `--twice` measures twice and
 * says whether the two runs agree.
 */
export function readOptions(given) {
  const options = { record: false, twice: false, accept: [] };
  for (let index = 0; index < given.length; index++) {
    const option = given[index];
    if (option === '--record') options.record = true;
    else if (option === '--twice') options.twice = true;
    else if (option === '--accept') {
      const measure = given[++index];
      if (measure === undefined || measure.startsWith('--'))
        throw new Error(`--accept needs the name of a measure\n${USAGE}`);
      options.accept.push(measure);
    } else throw new Error(`unknown option ${option}\n${USAGE}`);
  }
  if (options.accept.length > 0 && !options.record) throw new Error(`--accept is only for --record\n${USAGE}`);
  if (options.twice && options.record) throw new Error(`--twice records nothing: give it without --record\n${USAGE}`);
  return options;
}
