// Run from any directory after installing rustup target wasm32-unknown-unknown.
import { execFileSync } from 'node:child_process';
import { copyFileSync } from 'node:fs';

const root = new URL('../../', import.meta.url);
const output = execFileSync(
  'cargo',
  [
    'rustc',
    '--locked',
    '--release',
    '--example',
    'playground',
    '--target',
    'wasm32-unknown-unknown',
    '--message-format=json',
    '--',
    '-C',
    'link-arg=--max-memory=134217728',
    '-C',
    'strip=symbols',
  ],
  { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] },
);
const module = output
  .trim()
  .split('\n')
  .map((line) => JSON.parse(line))
  .find((event) => event.reason === 'compiler-artifact' && event.target.name === 'playground');
copyFileSync(
  module.filenames.find((path) => path.endsWith('.wasm')),
  new URL('web/playground.wasm', import.meta.url),
);
