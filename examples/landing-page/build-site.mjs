// Produce a fresh static site without requiring a running Ubi dev server.
import { execFileSync } from 'node:child_process';
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const project = fileURLToPath(new URL('.', import.meta.url));
const root = fileURLToPath(new URL('../../', import.meta.url));
const target = join(root, 'target');
mkdirSync(target, { recursive: true });
const output = mkdtempSync(join(target, 'ubi-site-'));
const modules = join(output, '__ubi', 'modules');
execFileSync(
  'cargo',
  [
    'run',
    '--locked',
    '--bin',
    'ubi',
    '--',
    'build',
    '--root',
    project,
    '--target',
    'web',
    '--out-dir',
    modules,
  ],
  { cwd: root, stdio: 'inherit' },
);
cpSync(join(project, 'web'), output, { recursive: true });
copyFileSync(join(project, 'Geist-LICENSE.txt'), join(output, 'Geist-LICENSE.txt'));
const wasm = new WebAssembly.Module(readFileSync(join(output, 'playground.wasm')));
if (!WebAssembly.Module.exports(wasm).some((entry) => entry.name === 'run_project')) {
  throw new Error('Rebuild the playground with build-playground.mjs');
}
console.log(output);
