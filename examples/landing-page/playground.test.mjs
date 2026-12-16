import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import components from './web/catalog.js';
import { validateView } from './web/ubi-ui/validate.mjs';

const module = new WebAssembly.Module(readFileSync(new URL('web/playground.wasm', import.meta.url)));

function invoke(source, format = false) {
  const api = new WebAssembly.Instance(module).exports;
  const bytes = new TextEncoder().encode(source);
  const ptr = api.reserve(bytes.length);
  new Uint8Array(api.memory.buffer, ptr, bytes.length).set(bytes);
  const size = api.execute(format);
  return JSON.parse(new TextDecoder().decode(new Uint8Array(api.memory.buffer, api.output(), size)));
}

test('browser module runs without host imports and formats valid Ubi', () => {
  assert.deepEqual(WebAssembly.Module.imports(module), []);
  const { formatted } = invoke('export fn main() -> int { 6*7 }', true);
  assert.match(formatted, /6 \* 7/);
  assert.equal(invoke(formatted).result, 42);
  assert.equal(invoke('export fn main() string = "Hello, 🌍"').result, 'Hello, 🌍');
});

test('browser module distinguishes compiler diagnostics and runtime faults', () => {
  const { errors } = invoke('export fn main() int = "no"');
  assert.equal(errors[0].code, 'UBI0020');
  assert.equal(errors[0].offset, 23);
  assert.match(invoke('export fn main() int = 1 / 0').error, /zero/);
  assert.match(invoke('export fn main(x: int) int = x').error, /argument count/);
});

function projectRunner() {
  const api = new WebAssembly.Instance(module).exports;
  return (request) => {
    const bytes = Buffer.from(JSON.stringify(request));
    const ptr = api.reserve(bytes.length);
    new Uint8Array(api.memory.buffer, ptr, bytes.length).set(bytes);
    const size = api.run_project();
    return JSON.parse(Buffer.from(api.memory.buffer, api.output(), size).toString());
  };
}

test('every catalog example is current and renders through the shipped playground', () => {
  const root = new URL('../../ubi-ui/', import.meta.url);
  const catalog = JSON.parse(readFileSync(new URL('catalog.json', root)));
  assert.deepEqual(
    components.map((item) => item.slug),
    catalog.map((item) => item.slug),
  );
  assert.equal(new Set(components.map((item) => item.slug)).size, catalog.length);
  for (const [i, item] of components.entries()) {
    const original = readFileSync(new URL(catalog[i].examples[0].source, root), 'utf8');
    assert.equal(
      item.source,
      original.replaceAll('\r\n', '\n').replaceAll('../../packages/ubi-ui/', './ubi_modules/@ubi/ui/'),
      item.slug,
    );
    const data = projectRunner()({ preview: true, files: { 'main.ubi': item.source } });
    assert.ok(data.view, item.slug + ': ' + JSON.stringify(data.error ?? data.errors));
    assert.doesNotThrow(() => validateView(data.view), item.slug);
  }
});

test('projects resolve nested imports and bundled packages and report the offending file', () => {
  const run = projectRunner();
  const files = {
    'main.ubi': 'import { leap } from "./helpers/day.ubi"; export fn main() bool = leap(2028)',
    'helpers/day.ubi':
      'import { validDate } from "@ubi/date"; export fn leap(y: int) bool = validDate(y,2,29)',
  };
  assert.equal(run({ files }).result, true);
  files['helpers/day.ubi'] = 'export fn leap(y: int) bool = 7';
  assert.ok(run({ files }).errors.some((error) => error.file === 'helpers/day.ubi'));
  files['ubi_modules/@ubi/date/lib.ubi'] = '';
  assert.match(run({ files }).error, /Invalid file/);
});

test('all seven package entry points are available without a registry', () => {
  const run = projectRunner();
  for (const [name, symbol] of Object.entries({
    date: 'validDate',
    forms: 'textField',
    pattern: 'regexSearch',
    router: 'navigate',
    state: 'history',
    http: 'postJson',
    ui: 'button',
  })) {
    const source = 'import { ' + symbol + ' } from "@ubi/' + name + '"; export fn main() int = 1';
    assert.deepEqual(run({ files: { 'main.ubi': source } }), { result: 1 }, name);
  }
});

test('Ubi UI keeps its checked program for events and clears it on recompile', () => {
  const run = projectRunner();
  const manifest = JSON.parse(
    readFileSync(new URL('../../ubi-ui/packages/ubi-ui/ubi.package.json', import.meta.url)),
  );
  const source = manifest.generators.counter['src/counter.ubi'].replace(
    '../ubi_modules',
    './ubi_modules',
  );
  const first = run({ preview: true, files: { 'main.ubi': source } });
  assert.equal(first.model, 0);
  const request = {
    event: { tag: 'Activate', values: [{ tag: 'Increment', values: [] }] },
    model: first.model,
  };
  const second = run(request);
  assert.equal(second.model, 1);
  assert.match(JSON.stringify(second.view), /Count: 1/);
  run({ files: { 'main.ubi': 'invalid' } });
  assert.match(run(request).error, /preview/);
});
