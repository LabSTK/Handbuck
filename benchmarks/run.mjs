// Measures what `cargo xtask build` left in `dist/`: the desktop app and the browser version.
//
//   cargo xtask benchmark             measure, and compare with the budgets and the last record
//   cargo xtask benchmark --record    the same, and keep the numbers for this machine
//   node benchmarks/run.mjs --twice   measure twice and say whether the two runs agree
//
// It opens the app's window and a Chrome window, many times. Leave the screen alone while it
// runs: a window that is hidden or not in front is drawn less often, which distorts the steps.
// What is measured, and how a record is read, is in `benchmarks/README.md`.

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { brotliCompressSync, constants as zlib } from 'node:zlib';
import { launchChrome, loadPage, TWENTY_MEGABITS } from './harness/chrome.mjs';
import { filesUnder } from './harness/files.mjs';
import { againstBudget, agree, compare, summarise } from './harness/numbers.mjs';
import { builtApp, machineName, requireBuilt, root, sizeOf, webBuild, workspaceVersion } from './harness/places.mjs';
import { runProgram } from './harness/program.mjs';
import { serve } from './harness/server.mjs';

const flags = new Set(process.argv.slice(2));
const APP_LAUNCHES = 20;
const PAGE_VISITS = 10;

const budgets = JSON.parse(readFileSync(join(root, 'benchmarks', 'budgets.json'), 'utf8'));
const expectedLine = `Version ${workspaceVersion()}`;

/** Fails loudly when a step was reached with the wrong thing on screen. */
function assertOnScreen(report, where) {
  if (report.info.version_shown !== expectedLine) {
    throw new Error(`${where} showed ${JSON.stringify(report.info.version_shown)}, not "${expectedLine}"`);
  }
}

async function measureApp() {
  const app = builtApp();
  requireBuilt(app.program);
  const runs = [];
  // One launch more than is counted: the first one after a build pays for things no later one
  // does, and is left out.
  for (let launch = 0; launch <= APP_LAUNCHES; launch++) {
    const report = await runProgram(app.program);
    assertOnScreen(report, 'the app');
    if (launch > 0) runs.push(report.steps);
    process.stdout.write('.');
  }
  process.stdout.write('\n');
  const step = (name) => summarise(runs.map((steps) => steps[name]));
  return {
    'app.main': step('main'),
    'app.setup': step('setup'),
    'app.window': step('window'),
    'app.script': step('script'),
    'app.shell': step('shell'),
    'app.version': step('version'),
    'app.bytes': sizeOf(app.bundle),
  };
}

async function measurePage() {
  requireBuilt(join(webBuild, 'index.html'));
  const files = filesUnder(webBuild);
  const compressed = files.reduce((total, file) => {
    const raw = readFileSync(file);
    const smaller = brotliCompressSync(raw, { params: { [zlib.BROTLI_PARAM_QUALITY]: 9 } });
    return total + Math.min(raw.length, smaller.length);
  }, 0);

  const server = await serve(webBuild);
  const browser = await launchChrome({ headless: false });
  try {
    // A first navigation in a browser that has just started costs several hundred milliseconds
    // that a visitor, whose browser is already running, never pays.
    const warmUp = await browser.newContext();
    await (await warmUp.newPage()).goto(`${server.url}index.html`);
    await warmUp.close();

    const visits = { local: [], slow: [], repeat: [] };
    const downloads = [];
    for (let visit = 0; visit < PAGE_VISITS; visit++) {
      for (const [name, network] of [
        ['local', null],
        ['slow', TWENTY_MEGABITS],
      ]) {
        const context = await browser.newContext();
        const sentBefore = server.sent();
        const first = await loadPage(context, server.url, { network });
        assertOnScreen(first, 'the page');
        visits[name].push(first.steps);
        if (name === 'local') {
          downloads.push(server.sent() - sentBefore);
          await first.page.close();
          const again = await loadPage(context, server.url);
          visits.repeat.push(again.steps);
        }
        await context.close();
      }
      process.stdout.write('.');
    }
    process.stdout.write('\n');
    const step = (name, key) => summarise(visits[name].map((steps) => steps[key]));
    return {
      'page.first-visit.script': step('local', 'script'),
      'page.first-visit.shell': step('local', 'shell'),
      'page.first-visit.version': step('local', 'version'),
      'page.first-visit-20mbps.shell': step('slow', 'shell'),
      'page.first-visit-20mbps.version': step('slow', 'version'),
      'page.repeat-visit.version': step('repeat', 'version'),
      'page.download.bytes': Math.round(summarise(downloads).median),
      'page.files.bytes': files.reduce((total, file) => total + sizeOf(file), 0),
      'page.files.compressed.bytes': compressed,
    };
  } finally {
    await browser.close();
    await server.close();
  }
}

async function measure() {
  console.log(`the desktop app, ${APP_LAUNCHES} launches`);
  const app = await measureApp();
  console.log(`the page in Chrome, ${PAGE_VISITS} visits of each kind`);
  const page = await measurePage();
  return { ...app, ...page };
}

function commit() {
  try {
    const hash = execFileSync('git', ['rev-parse', '--short', 'HEAD'], { cwd: root, encoding: 'utf8' }).trim();
    const changed = execFileSync('git', ['status', '--porcelain'], { cwd: root, encoding: 'utf8' }).trim() !== '';
    return changed ? `${hash} with changes` : hash;
  } catch {
    return 'none';
  }
}

const recordsFile = join(root, 'benchmarks', 'records', `${machineName()}.json`);
const records = existsSync(recordsFile) ? JSON.parse(readFileSync(recordsFile, 'utf8')) : [];
const last = records.at(-1);

const show = (value) =>
  typeof value === 'number'
    ? `${value.toLocaleString('en-US')} bytes`
    : `${value.median} ms (${value.min} to ${value.max}, spread ${value.spread}, ${value.runs} runs)`;

function report(measures) {
  let worse = 0;
  for (const [name, value] of Object.entries(measures)) {
    const notes = [];
    const budget = budgets[name];
    if (budget !== undefined) {
      const amount = typeof value === 'number' ? value : value.median;
      notes.push(`${againstBudget(amount, budget)} the budget of ${budget.toLocaleString('en-US')}`);
    }
    const recorded = last?.measures[name];
    if (recorded !== undefined && typeof value === 'number') {
      notes.push(
        `${(value - recorded).toLocaleString('en-US', { signDisplay: 'always' })} bytes since ${last.version}`,
      );
    } else if (recorded !== undefined) {
      const { verdict, change } = compare(recorded, value);
      notes.push(`${verdict} against ${last.version} (${change > 0 ? '+' : ''}${change} ms)`);
      if (verdict === 'worse') worse++;
    }
    console.log(`  ${name.padEnd(34)} ${show(value)}${notes.length ? `  [${notes.join('; ')}]` : ''}`);
  }
  return worse;
}

console.log(`machine: ${machineName()}; version ${workspaceVersion()}; commit ${commit()}`);
console.log('This opens the app and Chrome on the screen. Leave the screen alone until it is done.\n');

const measures = await measure();
console.log('');
let worse = report(measures);
if (!last) console.log('\nThere is no earlier record for this machine to compare with.');

if (flags.has('--twice')) {
  console.log('\nthe second run');
  const second = await measure();
  console.log('');
  report(second);
  const apart = Object.entries(measures).filter(
    ([name, value]) => typeof value !== 'number' && !agree(value, second[name]),
  );
  if (apart.length > 0) {
    console.log(`\nThe two runs do not agree within the spread for: ${apart.map(([name]) => name).join(', ')}`);
    worse++;
  } else {
    console.log('\nThe two runs agree within the spread for every step.');
  }
}

if (flags.has('--record')) {
  records.push({
    date: new Date().toISOString().slice(0, 10),
    version: workspaceVersion(),
    commit: commit(),
    measures,
  });
  mkdirSync(join(root, 'benchmarks', 'records'), { recursive: true });
  writeFileSync(recordsFile, `${JSON.stringify(records, null, 2)}\n`);
  console.log(`\nrecorded in ${recordsFile}`);
}

if (worse > 0 && !flags.has('--record')) {
  console.log('\nA step got worse by more than the noise.');
  process.exit(1);
}
