// Makes the generated part of the corpus: documents and a project that are the same on every
// machine and in every run, so that they need not be stored. Nothing here is a real document.
//
//   node corpus/generate.mjs            writes into corpus/generated/
//
//   document.md        2,007 lines: every kind of block the generator knows
//   document-20k.md    20,004 lines, about 2 MB: the large document of the speed budgets
//   project/           245 documents in folders: a small project
//
// P03 adds a project of 100,000 files.

import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, posix } from 'node:path';
import { fileURLToPath } from 'node:url';

const SEED = 20261203;

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
let rnd = mulberry32(SEED);
const pick = (arr) => arr[Math.floor(rnd() * arr.length)];
const int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));

const WORDS = `document editor workspace repository agent review change block source render view
file format plain text table heading paragraph section outline link image code diff merge
baseline history commit branch draft version reader writer developer team project plan
specification decision requirement constraint option trade-off risk measure budget startup
window frame parse index search watch update conflict anchor comment suggestion export theme
platform desktop mobile browser native shell core library module interface protocol cache
latency memory size build release test sample result number evidence choice direction`.split(/\s+/);

function sentence() {
  const n = int(8, 22);
  const words = [];
  for (let i = 0; i < n; i++) {
    let w = pick(WORDS);
    const r = rnd();
    if (r < 0.04) w = `**${w}**`;
    else if (r < 0.08) w = `*${w}*`;
    else if (r < 0.11) w = `\`${w}\``;
    else if (r < 0.13) w = `[${w}](https://example.com/${w})`;
    words.push(w);
  }
  const s = words.join(' ');
  return s.charAt(0).toUpperCase() + s.slice(1) + '.';
}
const paragraph = () => Array.from({ length: int(2, 5) }, sentence).join(' ');
const title = () => {
  const n = int(2, 5);
  const t = Array.from({ length: n }, () => pick(WORDS)).join(' ');
  return t.charAt(0).toUpperCase() + t.slice(1);
};

function list(lines) {
  const n = int(3, 7);
  for (let i = 0; i < n; i++) {
    lines.push(`- ${sentence()}`);
    if (rnd() < 0.3) {
      const m = int(1, 3);
      for (let j = 0; j < m; j++) lines.push(`  - ${sentence()}`);
    }
  }
}
function ordered(lines) {
  const n = int(3, 6);
  for (let i = 1; i <= n; i++) lines.push(`${i}. ${sentence()}`);
}
function tasks(lines) {
  const n = int(3, 6);
  for (let i = 0; i < n; i++) lines.push(`- [${rnd() < 0.5 ? 'x' : ' '}] ${sentence()}`);
}
function table(lines) {
  const cols = int(3, 5);
  const rows = int(3, 8);
  const head = Array.from({ length: cols }, () => title());
  lines.push(`| ${head.join(' | ')} |`);
  lines.push(`|${head.map(() => '---').join('|')}|`);
  for (let r = 0; r < rows; r++) {
    lines.push(`| ${Array.from({ length: cols }, () => `${pick(WORDS)} ${pick(WORDS)} ${int(1, 999)}`).join(' | ')} |`);
  }
}
function code(lines) {
  const lang = pick(['rust', 'kotlin', 'ts', 'json', 'bash']);
  lines.push('```' + lang);
  const n = int(4, 12);
  for (let i = 0; i < n; i++) {
    const indent = '  '.repeat(int(0, 2));
    lines.push(`${indent}${pick(WORDS)}_${pick(WORDS)}(${pick(WORDS)}, ${int(0, 99)});`);
  }
  lines.push('```');
}
function quote(lines) {
  const n = int(1, 3);
  for (let i = 0; i < n; i++) lines.push(`> ${sentence()}`);
}

function makeDoc(targetLines) {
  const lines = ['# Handbuck handbook', '', paragraph(), ''];
  let section = 0;
  while (lines.length < targetLines) {
    section++;
    lines.push(`## ${section}. ${title()}`, '', paragraph(), '');
    const subs = int(1, 3);
    for (let s = 1; s <= subs; s++) {
      lines.push(`### ${section}.${s} ${title()}`, '', paragraph(), '');
      const blocks = int(2, 4);
      for (let b = 0; b < blocks; b++) {
        const kind = pick(['list', 'ordered', 'tasks', 'table', 'code', 'quote', 'para', 'para']);
        if (kind === 'list') list(lines);
        else if (kind === 'ordered') ordered(lines);
        else if (kind === 'tasks') tasks(lines);
        else if (kind === 'table') table(lines);
        else if (kind === 'code') code(lines);
        else if (kind === 'quote') quote(lines);
        else lines.push(paragraph());
        lines.push('');
      }
    }
    if (rnd() < 0.3) lines.push('---', '');
  }
  return lines.join('\n') + '\n';
}

function makeProject() {
  const top = ['docs', 'specs', 'plans', 'notes', 'guides', 'src', 'tools', 'archive'];
  const tree = [];
  const files = [];
  const dirNode = (name) => ({ name, type: 'dir', children: [] });
  const fileNode = (name) => ({ name, type: 'file' });
  for (const t of top) {
    const d = dirNode(t);
    const subdirs = int(2, 5);
    for (let i = 0; i < subdirs; i++) {
      const sd = dirNode(`${pick(WORDS)}-${i + 1}`);
      const n = int(4, 10);
      for (let f = 0; f < n; f++) {
        const name = `${pick(WORDS)}-${pick(WORDS)}-${f + 1}.md`;
        sd.children.push(fileNode(name));
        files.push([posix.join(t, sd.name, name), `# ${title()}\n\n${paragraph()}\n`]);
      }
      d.children.push(sd);
    }
    const n = int(2, 6);
    for (let f = 0; f < n; f++) {
      const name = `${pick(WORDS)}-${f + 1}.md`;
      d.children.push(fileNode(name));
      files.push([posix.join(t, name), `# ${title()}\n\n${paragraph()}\n`]);
    }
    tree.push(d);
  }
  for (const name of ['AGENTS.md', 'CHANGELOG.md', 'README.md', 'ROADMAP.md']) {
    tree.push(fileNode(name));
    files.push([name, `# ${name.replace('.md', '')}\n\n${paragraph()}\n`]);
  }
  const sort = (nodes) => {
    nodes.sort((a, b) => (a.type === b.type ? a.name.localeCompare(b.name) : a.type === 'dir' ? -1 : 1));
    for (const n of nodes) if (n.children) sort(n.children);
  };
  sort(tree);
  return { tree, files };
}

/**
 * Every generated file, as [path inside the corpus, content]. The same on every call and on every
 * system: the parts of a path are separated by `/`.
 */
export function generate() {
  rnd = mulberry32(SEED);
  const document = makeDoc(2000);
  const { files } = makeProject();
  // The large document comes last so that the random stream above stays as it is.
  const large = makeDoc(20000);
  return [
    ['document.md', document],
    ['document-20k.md', large],
    ...files.map(([path, content]) => [posix.join('project', path), content]),
  ];
}

export function writeCorpus(folder) {
  rmSync(folder, { recursive: true, force: true });
  const files = generate();
  for (const [path, content] of files) {
    const file = join(folder, ...path.split('/'));
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, content);
  }
  return files;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const folder = join(dirname(fileURLToPath(import.meta.url)), 'generated');
  const files = writeCorpus(folder);
  console.log(`wrote ${files.length} files into ${folder}`);
}
