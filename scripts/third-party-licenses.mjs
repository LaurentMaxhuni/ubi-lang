// Collect license notices for the crates linked into release builds.
// Run with no arguments to update the file, or --check to fail if it is stale.
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const output = 'THIRD-PARTY-LICENSES.txt';
const targets = [
  'x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu',
  'aarch64-apple-darwin', 'x86_64-apple-darwin',
];
const options = { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 };
const features = ['--locked', '--features', 'native-ui'];
const { packages } = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', ...features], options));
const linked = new Set();
for (const target of targets) {
  const tree = execFileSync('cargo', [
    'tree', ...features, '-e', 'normal', '--target', target, '--prefix', 'none', '--format', '{p}',
  ], options);
  for (const line of tree.split('\n')) {
    const match = line.match(/^(\S+) v(\S+)/);
    if (match) linked.add(match[1] + ' ' + match[2]);
  }
}
const compare = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const crates = packages
  .filter((pkg) => pkg.source && linked.has(pkg.name + ' ' + pkg.version))
  .sort((a, b) => compare(a.name, b.name) || compare(a.version, b.version));
const texts = new Map();
const list = crates.map((pkg) => {
  const dir = dirname(pkg.manifest_path);
  const files = readdirSync(dir, { withFileTypes: true })
    .filter((file) => file.isFile() && /^(licen[cs]e|copying|notice|unlicense)/i.test(file.name))
    .map((file) => file.name)
    .sort(compare);
  const name = pkg.name + ' ' + pkg.version;
  for (const file of files) {
    const text = readFileSync(join(dir, file), 'utf8')
      .replace(/\r\n?/g, '\n').split('\n').map((line) => line.trimEnd()).join('\n').trim();
    texts.set(text, [...(texts.get(text) ?? []), name]);
  }
  const authors = files.length || !pkg.authors.length ? '' : ' by ' + pkg.authors.join(', ').replace(/ <[^>]*>/g, '');
  return `${name}${authors}: ${pkg.license ?? 'see notice'} ${pkg.repository ?? ''}`.trim();
});
const notices = [...texts].map(([text, names]) => `==== ${[...new Set(names)].join(', ')} ====\n\n${text}\n`);
const result = `Rust crates linked into Ubi\n\n${list.join('\n')}\n\n${notices.join('\n')}`;
if (process.argv[2] === '--check') {
  if (readFileSync(output, 'utf8').replace(/\r\n/g, '\n') !== result) {
    throw new Error(`${output} is stale. Run node scripts/third-party-licenses.mjs`);
  }
} else {
  writeFileSync(output, result);
}
console.log(`${crates.length} crates, ${notices.length} notices`);
