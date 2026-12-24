// Starts a program the way the harness starts the desktop app, and waits for its report.
//
// The protocol, which `app/src-tauri/src/harness.rs` implements for the app:
//
//   HANDBUCK_HARNESS_OUT         the file the program appends its report to, as one line of JSON
//   HANDBUCK_HARNESS_STARTED_AT  when the harness started it, in milliseconds since 1970
//   HANDBUCK_HARNESS_EXIT        "1": leave as soon as the report is written
//   HANDBUCK_HARNESS_TASK        what to do before reporting, for example "contract"
//
// The report: {"version": "0.1.0", "steps": {"main": 12.3, …}, "info": {…}}, where every step is
// in milliseconds since HANDBUCK_HARNESS_STARTED_AT. Started without HANDBUCK_HARNESS_OUT, the
// program reports nothing and behaves as it does for a person.

import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const sleep = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

export async function runProgram(program, programArguments = [], { task = '', timeout = 60000 } = {}) {
  const work = mkdtempSync(join(tmpdir(), 'handbuck-harness-'));
  const out = join(work, 'report.jsonl');
  const child = spawn(program, programArguments, {
    stdio: 'ignore',
    env: {
      ...process.env,
      HANDBUCK_HARNESS_OUT: out,
      HANDBUCK_HARNESS_STARTED_AT: String(Date.now()),
      HANDBUCK_HARNESS_EXIT: '1',
      HANDBUCK_HARNESS_TASK: task,
    },
  });
  let exited = false;
  let failure = null;
  child.on('exit', () => {
    exited = true;
  });
  child.on('error', (error) => {
    exited = true;
    failure = error.message;
  });

  try {
    const deadline = Date.now() + timeout;
    let line = null;
    while (line === null && Date.now() < deadline) {
      if (existsSync(out)) {
        const text = readFileSync(out, 'utf8');
        if (text.includes('\n')) line = text.split('\n')[0];
      }
      if (line === null) {
        if (exited) break;
        await sleep(5);
      }
    }
    if (line === null) {
      throw new Error(failure ?? (exited ? 'the program left without a report' : `no report within ${timeout} ms`));
    }
    // The program leaves by itself once the report is written. Give it a moment before insisting.
    const patience = Date.now() + 5000;
    while (!exited && Date.now() < patience) await sleep(10);
    return JSON.parse(line);
  } finally {
    if (!exited) child.kill('SIGKILL');
    rmSync(work, { recursive: true, force: true });
  }
}
