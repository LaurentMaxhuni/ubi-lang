// Runs every example in the built documentation with the real CLI.
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { describe, runnable } from './web/docs-run.js';

const root = process.env.UBI_SITE_DIR;
const exe = process.platform === 'win32' ? '.exe' : '';
const ubi = resolve(process.env.UBI ?? fileURLToPath(new URL('../../target/debug/ubi' + exe, import.meta.url)));
const read = (path) => readFileSync(join(root, path), 'utf8');
const decode = (html) => html.replace(/<[^>]+>/g, '').replace(/&(lt|gt|quot|#39|#x27|amp);/g,
  (_, name) => ({ lt: '<', gt: '>', quot: '"', '#39': "'", '#x27': "'", amp: '&' })[name]);
const sidebar = [...read('docs.html').match(/<div id="contents"[\s\S]*?<\/aside>/)[0]
  .matchAll(/<a href="\/(docs\/[^"]+)"/g)].map(([, path]) => path);

function blocks(path) {
  const html = read(path);
  const found = [...html.matchAll(/<div class="source" data-kind="([^"]+)" data-file="([^"]*)">[\s\S]*?<pre[^>]*>\s*<code>([\s\S]*?)<\/code>\s*<\/pre>/g)]
    .map(([, kind, file, code]) => ({ kind, file, code: decode(code) }));
  assert.equal(found.length, html.split('<div class="source"').length - 1, path + ' has a block this test cannot read');
  return found;
}

function start(program, args, cwd) {
  return new Promise((done) => execFile(program, args, { cwd, encoding: 'utf8', timeout: 180000 },
    (error, stdout, stderr) => done({ failed: Boolean(error), text: (stdout + stderr).replaceAll('\r\n', '\n').trim() })));
}

// Building an app and opening its window need a CLI with the native UI feature.
const ran = new Set(['new', 'add', 'check', 'test', 'build']);
async function replay(paths) {
  const folder = mkdtempSync(join(tmpdir(), 'ubi-docs-'));
  let cwd = folder;
  try {
    for (const path of paths) {
      // The playground already has the bundled packages, so its page never installs one.
      if (path === 'docs/playground.html') await start(ubi, ['add', '@ubi/date'], cwd);
      for (const { kind, file, code } of blocks(path)) {
        const where = path + '\n' + code;
        if (kind === 'file') {
          mkdirSync(dirname(join(cwd, file)), { recursive: true });
          writeFileSync(join(cwd, file), code + '\n');
        } else if (kind === 'output') {
          const { failed, text } = await start(ubi, ['run', 'main.ubi', '--engine', 'interpreter'], cwd);
          assert.ok(!failed, where + '\n' + text);
          assert.equal(text, code.trim(), path);
        } else if (kind === 'printed') {
          const { text } = await start(join(cwd, '.ubi-build', 'ubi-app' + exe), [], cwd);
          assert.equal(text, code.trim(), path);
        } else if (kind === 'error') {
          const { failed, text } = await start(ubi, ['check', 'main.ubi'], cwd);
          assert.ok(failed, where);
          assert.ok(text.includes(code.trim()), where + '\nThe compiler said:\n' + text);
        } else if (kind === 'terminal') {
          for (const line of code.split('\n')) {
            const [program, command, ...rest] = line.split(' ');
            if (program === 'cd') cwd = join(cwd, command);
            else {
              assert.equal(program, 'ubi', where);
              if (!ran.has(command)) continue;
              const { failed, text } = await start(ubi, [command, ...rest], cwd);
              assert.ok(!failed, path + '\n' + line + '\n' + text);
            }
          }
        }
      }
    }
  } finally {
    rmSync(folder, { recursive: true, force: true, maxRetries: 3 });
  }
}

test('the sidebar lists every guide', () => {
  assert.deepEqual([...sidebar].sort(), readdirSync(join(root, 'docs')).map((file) => 'docs/' + file).sort());
});

test('links between pages reach a page and a section', () => {
  for (const path of ['docs.html', ...sidebar, 'get-started.html', 'platforms.html', 'playground.html']) {
    for (const [, link] of read(path).matchAll(/<a [^>]*href="([/#][^"]*)"/g)) {
      const [target, hash] = link.split('#');
      const file = target === '' ? path : target === '/' ? 'index.html' : target.slice(1);
      assert.ok(existsSync(join(root, file)), path + ' links to ' + link);
      // platforms.html fills in its sections with a script.
      if (hash && file.startsWith('docs')) assert.ok(read(file).includes(`id="${hash}"`), path + ' links to ' + link);
    }
  }
});

test('section addresses on a page are different', () => {
  for (const path of sidebar) {
    const ids = [...read(path).matchAll(/ id="([^"]+)"/g)].map(([, id]) => id);
    assert.equal(new Set(ids).size, ids.length, path);
  }
});

// The app pages continue one project, so they run in order.
const app = sidebar.filter((path) => path.startsWith('docs/app-'));
test('documentation examples', { concurrency: 4 }, async (t) => {
  await Promise.all([
    t.test('the app tutorial', () => replay(app)),
    ...sidebar.filter((path) => !app.includes(path)).map((path) => t.test(path, () => replay([path]))),
  ]);
});

const wasm = new WebAssembly.Module(readFileSync(join(root, 'playground.wasm')));
function press(files) {
  const api = new WebAssembly.Instance(wasm).exports;
  const bytes = new TextEncoder().encode(JSON.stringify({ files }));
  const address = api.reserve(bytes.length);
  new Uint8Array(api.memory.buffer, address, bytes.length).set(bytes);
  const size = api.run_project();
  return JSON.parse(new TextDecoder().decode(new Uint8Array(api.memory.buffer, api.output(), size)));
}
test('the Run button gives the results shown on the page', () => {
  let count = 0;
  for (const path of sidebar) {
    const files = {};
    for (const { kind, file, code } of blocks(path)) {
      if (kind === 'file') files[file] = code;
      if ((kind !== 'output' && kind !== 'error') || !runnable(files['main.ubi'])) continue;
      const result = describe(press(files), files);
      // The page shows the first error, without the name that the command line adds to its code.
      if (kind === 'error') assert.ok(result.startsWith(code.replace(/^(\[error UBI\d+): .*\]/, '$1]')), path + '\n' + result);
      else assert.equal(result, code, path);
      count++;
    }
  }
  assert.ok(count > 50);
});
