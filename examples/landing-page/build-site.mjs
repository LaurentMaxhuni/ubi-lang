// Produce a fresh static site without requiring a running Ubi dev server.
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const project = fileURLToPath(new URL('.', import.meta.url));
const root = fileURLToPath(new URL('../../', import.meta.url));
const target = join(root, 'target');
mkdirSync(target, { recursive: true });
const output = mkdtempSync(join(target, 'ubi-site-'));
execFileSync(
  'cargo',
  [
    'run',
    '--locked',
    '--bin',
    'ubi',
    '--',
    'package',
    '--root',
    project,
    '--target',
    'web',
    '--out-dir',
    output,
  ],
  { cwd: root, stdio: 'inherit' },
);
const origin = 'https://ubi-lang.vercel.app';
// Serve the repository's installer so the site always offers the latest release.
copyFileSync(join(root, 'scripts', 'install.ps1'), join(output, 'install.ps1'));
// Keep downloadable guides in sync with this build, including repo links.
const [, version] = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^version = "(.+)"/m);
// A file added since the release isn't in its tag, so link to main for those.
const refFor = (path) =>
  spawnSync('git', ['cat-file', '-e', `v${version}:${path}`], { cwd: root }).status === 0 ? `v${version}` : 'main';
const repository = 'https://github.com/LaurentMaxhuni/ubi-lang/blob/';
for (const name of ['AI', 'TOUR', 'REFERENCE']) {
  const source = readFileSync(join(root, 'docs', name + '.md'), 'utf8');
  writeFileSync(join(output, name + '.md'), source.replace(/\]\((?!https?:|#)([^)]+)\)/g,
    (_, link) => {
      if (/^(AI|TOUR|REFERENCE)\.md(#|$)/.test(link)) return `](${new URL(link, origin).href})`;
      const { pathname, hash } = new URL(link, 'https://repository/docs/');
      return `](${repository}${refFor(decodeURIComponent(pathname.slice(1)))}${pathname}${hash})`;
    }));
}
copyFileSync(join(project, 'Geist-LICENSE.txt'), join(output, 'Geist-LICENSE.txt'));
const wasm = new WebAssembly.Module(readFileSync(join(output, 'playground.wasm')));
if (!WebAssembly.Module.exports(wasm).some((entry) => entry.name === 'run_project')) {
  throw new Error('Rebuild the playground with build-playground.mjs');
}
console.log(output);
