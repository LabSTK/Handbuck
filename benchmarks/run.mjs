// Measures the core by itself, and what `cargo xtask build` left in `dist/debug/`: the desktop
// app and the browser version, in the debug build, which alone can report its steps.
//
//   cargo xtask benchmark                      measure, and compare with the budgets and with the
//                                              lowest number recorded for each step on this machine
//   cargo xtask benchmark --record             the same, and keep the numbers for this machine,
//                                              unless a step got worse
//   cargo xtask benchmark --record --accept <measure>
//                                              keep them although that step got worse: the owner
//                                              accepted it
//   node benchmarks/run.mjs --twice            measure twice and say whether the two runs agree
//
// It opens the app's window and a Chrome window, many times. Leave the screen alone while it
// runs: a window that is hidden or not in front is drawn less often, which distorts the steps.
// What is measured, and how a record is read, is in `benchmarks/README.md`.

import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { brotliCompressSync, constants as zlib } from 'node:zlib';
import { writeCorpus } from '../corpus/generate.mjs';
import { launchChrome, loadPage, TWENTY_MEGABITS } from './harness/chrome.mjs';
import { conclude } from './harness/conclude.mjs';
import { readCoreReport } from './harness/core.mjs';
import { filesUnder } from './harness/files.mjs';
import { summarise } from './harness/numbers.mjs';
import { readOptions } from './harness/options.mjs';
import {
  builtApp,
  machineName,
  PAGE_ICON,
  requireBuilt,
  root,
  sizeOf,
  webBuild,
  workspaceVersion,
} from './harness/places.mjs';
import { runProgram } from './harness/program.mjs';
import { serve } from './harness/server.mjs';

let options;
try {
  options = readOptions(process.argv.slice(2));
} catch (error) {
  console.error(error.message);
  process.exit(2);
}
const APP_LAUNCHES = 20;
const PAGE_VISITS = 10;
// One start of the measuring program differs from the next by more than its runs differ among
// themselves, so the core is measured in several starts and their runs are summarised together.
const CORE_STARTS = 5;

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
        const askedBefore = server.asked().length;
        const first = await loadPage(context, server.url, { network });
        assertOnScreen(first, 'the page');
        visits[name].push(first.steps);
        if (name === 'local') {
          // What this visit downloaded until everything was on screen. The page's icon is left
          // out: the browser fetches it by itself, at a moment of its own, before or after this.
          const downloaded = server
            .asked()
            .slice(askedBefore)
            .filter((one) => one.path !== PAGE_ICON)
            .reduce((total, one) => total + (one.bytes ?? 0), 0);
          downloads.push(downloaded);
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

/**
 * The core by itself, on the generated documents: parsing, and one keystroke followed by parsing
 * again and comparing. It is timed by a program of its own, compiled as the core is for the
 * desktop app, and started several times. No window is opened for it.
 */
function measureCore() {
  const corpus = join(root, 'corpus', 'generated');
  writeCorpus(corpus);
  const documents = ['document', 'document-20k'].map((name) => `${name}=${join(corpus, `${name}.md`)}`);
  let output = '';
  for (let start = 0; start < CORE_STARTS; start++) {
    output += execFileSync(
      process.env.CARGO ?? 'cargo',
      [
        'run',
        '--release',
        '--locked',
        '--quiet',
        '--package',
        'handbuck-core',
        '--example',
        'measure',
        '--',
        ...documents,
      ],
      // What the program says for a person, beside its measures, is shown for the last start only.
      { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', start === CORE_STARTS - 1 ? 'inherit' : 'ignore'] },
    );
  }
  return readCoreReport(output);
}

async function measure() {
  console.log(`the core, on the generated documents, ${CORE_STARTS} starts`);
  const core = measureCore();
  console.log(`the desktop app, ${APP_LAUNCHES} launches`);
  const app = await measureApp();
  console.log(`the page in Chrome, ${PAGE_VISITS} visits of each kind`);
  const page = await measurePage();
  return { ...core, ...app, ...page };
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

console.log(`machine: ${machineName()}; version ${workspaceVersion()}; commit ${commit()}`);
console.log('This opens the app and Chrome on the screen. Leave the screen alone until it is done.\n');

const measures = await measure();
let second;
if (options.twice) {
  console.log('\nthe second run');
  second = await measure();
}

const stamp = { date: new Date().toISOString().slice(0, 10), version: workspaceVersion(), commit: commit() };
const conclusion = conclude({ measures, second, records, budgets, options, stamp });
console.log(conclusion.say.join('\n'));
if (conclusion.record) {
  mkdirSync(join(root, 'benchmarks', 'records'), { recursive: true });
  writeFileSync(recordsFile, `${JSON.stringify([...records, conclusion.record], null, 2)}\n`);
  console.log(`\nrecorded in ${recordsFile}`);
}
if (conclusion.failed) process.exit(1);
