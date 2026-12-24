// A stand-in for the desktop app, for the harness's own tests: it follows the protocol of
// `program.mjs` and opens no window.
import { appendFileSync } from 'node:fs';

const mode = process.argv[2] ?? 'report';
const startedAt = Number(process.env.HANDBUCK_HARNESS_STARTED_AT);
if (mode === 'silent') process.exit(0);
setTimeout(() => {
  const report = {
    version: '0.0.0',
    steps: { main: 1, window: Date.now() - startedAt },
    info: { task: process.env.HANDBUCK_HARNESS_TASK },
  };
  appendFileSync(process.env.HANDBUCK_HARNESS_OUT, `${JSON.stringify(report)}\n`);
  if (process.env.HANDBUCK_HARNESS_EXIT === '1') process.exit(0);
}, 20);
