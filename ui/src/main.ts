import './shell/shell.css';
import { clock, createBridge, reportToHarness } from '#platform';
import { mountShell } from './shell/mount';

const scriptStarted = clock();

// Only when the harness started the page: note from the first moment what the content security
// policy refuses, so that a test can show the page tried nothing it may not do.
const harness = window.__handbuckHarness;
const refusedByThePolicy: string[] = [];
if (harness) {
  document.addEventListener('securitypolicyviolation', (event) => {
    refusedByThePolicy.push(`${event.effectiveDirective} ${event.blockedURI}`);
  });
}

const target = document.getElementById('app');
if (!target) throw new Error('index.html has no #app');

const bridge = createBridge();
const shell = mountShell(target);

/** Resolves once the browser has drawn what is in the page now. */
const painted = () =>
  new Promise<number>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(clock()))));

const shellPainted = painted();
const version = bridge.request({ type: 'about' }).then((response) => {
  if (response.type !== 'about') throw new Error(response.type);
  shell.showVersion(response.version);
  return response.version;
});
version.catch(() => shell.showCoreDidNotAnswer());

// Only when the harness started the page: report the steps it measures.
if (harness) {
  const steps = (async () => ({
    script: scriptStarted,
    shell: await shellPainted,
    version: await version.then(painted),
  }))();
  void import('./harness').then(({ reportWhenDone }) =>
    reportWhenDone(harness, bridge, steps, version, refusedByThePolicy, reportToHarness),
  );
}
