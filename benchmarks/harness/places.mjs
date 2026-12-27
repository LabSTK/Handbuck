// Where things are, for the scripts that drive what `cargo xtask build` left in `dist/debug/`.

import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { cpus } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');

/**
 * Which of the two builds these scripts drive: the debug build, in `dist/debug/`, which alone can
 * report to them. Only the checks that `cargo xtask build --release` ends with name the release
 * build, in `dist/release/`, by setting `HANDBUCK_BUILD`.
 */
export const build = process.env.HANDBUCK_BUILD === 'release' ? 'release' : 'debug';
export const webBuild = join(root, 'dist', build, 'web');
/** The interface as it was built for the desktop app. The shell embeds this folder. */
export const appInterface = join(root, 'ui', build === 'release' ? 'dist-app-release' : 'dist-app');
/** The icon of the built page, as the page names it. The browser fetches it by itself. */
export const PAGE_ICON = '/icon.png';

/** The built desktop app on this system: the program to start, and what its size is measured on. */
export function builtApp() {
  if (process.platform === 'darwin') {
    const bundle = join(root, 'dist', build, 'Handbuck.app');
    return { program: join(bundle, 'Contents', 'MacOS', 'handbuck-app'), bundle };
  }
  throw new Error(`The desktop app is built on macOS only until P07 (this is ${process.platform}).`);
}

export function requireBuilt(path) {
  const command = build === 'release' ? 'cargo xtask build --release' : 'cargo xtask build';
  if (!existsSync(path)) throw new Error(`${path} is missing. Run \`${command}\` first.`);
  return path;
}

/** The version of Handbuck, from the one place it is written. */
export function workspaceVersion() {
  const manifest = readFileSync(join(root, 'Cargo.toml'), 'utf8');
  const section = manifest.split('[workspace.package]')[1] ?? '';
  const version = /^version\s*=\s*"([^"]+)"/m.exec(section)?.[1];
  if (!version) throw new Error('Cargo.toml has no [workspace.package] version');
  return version;
}

/** The size of a file, or of a folder and everything in it, in bytes. */
export function sizeOf(path) {
  const stat = statSync(path);
  if (!stat.isDirectory()) return stat.size;
  let total = 0;
  for (const entry of readdirSync(path, { withFileTypes: true })) {
    if (!entry.isSymbolicLink()) total += sizeOf(join(path, entry.name));
  }
  return total;
}

/**
 * The name numbers are recorded under. It is made from the system and the processor and never
 * from the machine's own name, which may hold a person's name and would end up in a public
 * repository.
 */
export function machineName() {
  const processor = (cpus()[0]?.model ?? 'unknown')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
  return `${process.platform}-${process.arch}-${processor}`;
}
