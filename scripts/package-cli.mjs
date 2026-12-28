import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { once } from 'node:events';

const windows = process.platform === 'win32';
const binary = windows ? 'ubi.exe' : 'ubi';
const platform = { win32: 'windows', darwin: 'macos', linux: 'linux' }[process.platform];
const { packages } = JSON.parse(execFileSync('cargo', ['metadata', '--locked', '--no-deps', '--format-version', '1']));
const { version } = packages.find(pkg => pkg.name === 'ubi-lang');
const tag = 'v' + version;
if (process.argv[2]) assert.equal(process.argv[2], tag, 'Release tag must match Cargo.toml');
const name = ['ubi', tag, platform, process.arch].join('-') + (windows ? '.zip' : '.tar.gz');
const output = resolve('target/cli-release');
mkdirSync(output, { recursive: true });
const tar = windows ? join(process.env.SystemRoot, 'System32', 'tar.exe') : 'tar';
const dir = mkdtempSync(join(tmpdir(), 'ubi-release-'));
try {
  const archive = join(dir, name);
  writeFileSync(join(dir, 'LICENSES.txt'), execFileSync(resolve('target/release', binary), ['--licenses']));
  execFileSync(tar, [
    windows ? '-acf' : '-czf', archive,
    '-C', 'target/release', binary,
    '-C', dir, 'LICENSES.txt',
  ]);
  execFileSync(tar, ['-xf', archive, '-C', dir]);
  const ubi = join(dir, binary);
  const options = { cwd: dir, env: { ...process.env, PATH: '' }, encoding: 'utf8', timeout: 30000 };
  assert.equal(execFileSync(ubi, ['--version'], options).trim(), 'ubi ' + version);
  // The install scripts ask for the menu with --probe before opening it.
  assert.equal(execFileSync(ubi, ['setup', '--probe'], options), '');
  assert.match(execFileSync(ubi, ['setup', '--yes', '--dry-run'], options), /^Ubi {2}/);
  execFileSync(ubi, ['new', 'counter', '--template', 'universal'], options);
  const counter = { ...options, cwd: join(dir, 'counter') };
  execFileSync(ubi, ['test'], counter);
  for (const target of ['desktop', 'web', 'mobile']) {
    execFileSync(ubi, ['check', '--target', target], counter);
  }
  assert.equal(execFileSync(ubi, [
    'run', 'src/counter.ubi', '--engine', 'interpreter', '--function', 'init',
  ], counter).trim(), '0');
  // Run a real Ubi program from the extracted archive with Node off PATH.
  for (const file of ['report.ubi', 'notes.txt']) {
    copyFileSync(resolve('examples/node-free', file), join(dir, file));
  }
  const report = execFileSync(ubi, [
    'run', 'report.ubi', '--engine', 'interpreter', '--args', JSON.stringify(['Daily report']),
    '--read-file', 'input=notes.txt', '--create-file', 'output=report.txt',
  ], options);
  assert.deepEqual(JSON.parse(report), { tag: 'Ok', values: ['Created report'] });
  assert.equal(
    readFileSync(join(dir, 'report.txt'), 'utf8'),
    'Daily report\n\n' + readFileSync(join(dir, 'notes.txt'), 'utf8'),
  );
  // Package apps with no tools on PATH, then run each from its single file.
  const suffix = windows ? '.exe' : '';
  execFileSync(ubi, ['add', '@ubi/ui'], options);
  execFileSync(ubi, ['generate', 'counter'], options);
  execFileSync(ubi, ['package', 'src/counter.ubi', '--target', 'desktop', '--standalone', '--services', '--out-dir', 'apps'], options);
  execFileSync(join(dir, 'apps', 'ubi-app' + suffix), ['--check'], options);
  execFileSync(ubi, ['new', 'api', '--template', 'api'], options);
  execFileSync(ubi, ['package', '--root', 'api', '--target', 'server', '--standalone', '--out-dir', 'apps'], options);
  const api = spawn(join(dir, 'apps', 'ubi-server' + suffix), ['--port', '0', '--shutdown-stdin'], { ...options, stdio: ['pipe', 'pipe', 'inherit'] });
  const stopped = once(api, 'close');
  try {
    const [line] = await once(createInterface({ input: api.stdout }), 'line', { signal: AbortSignal.timeout(10000) });
    const response = await fetch(line.match(/http:\S+/)[0] + 'health', { signal: AbortSignal.timeout(5000) });
    assert.equal(response.status, 200);
  } finally {
    api.stdin.end();
    await stopped;
  }
  execFileSync(ubi, ['new', 'starter'], options);
  options.cwd = join(dir, 'starter');
  for (const args of [['check', '--target', 'web'], ['test'], ['build', '--target', 'web']]) {
    execFileSync(ubi, args, { ...options, stdio: 'inherit' });
  }
  const server = spawn(ubi, ['dev', '--port', '0'], { ...options, stdio: ['ignore', 'pipe', 'inherit'] });
  const closed = once(server, 'close');
  try {
    const lines = createInterface({ input: server.stdout });
    const [line] = await once(lines, 'line', { signal: AbortSignal.timeout(10000) });
    const [url] = line.match(/http:\/\/127\.0\.0\.1:\d+/);
    for (const path of ['/', '/__ubi/modules/src/main.mjs']) {
      const response = await fetch(url + path, { signal: AbortSignal.timeout(5000) });
      assert.equal(response.status, 200, path);
      assert.ok((await response.text()).length > 0);
    }
  } finally {
    server.kill();
    await closed;
  }
  const bytes = readFileSync(archive);
  const digest = createHash('sha256').update(bytes).digest('hex');
  writeFileSync(join(output, name), bytes);
  writeFileSync(join(output, name + '.sha256'), digest + '  ' + name + '\n');
  console.log('Verified', name, digest);
} finally {
  rmSync(dir, { recursive: true, force: true });
}
