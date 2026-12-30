import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import components from './web/catalog.js';
import { validateView } from './web/ubi-ui/validate.mjs';
import { outputText } from './web/samples.js';

const root = process.env.UBI_SITE_DIR;
const { packages: libraries, examples } = await import(pathToFileURL(join(root, 'modules/src/main.mjs')));
const withSource = item => ({ ...item, source: readFileSync(join(root, item.sample), 'utf8') });
const packages = libraries().map(withSource);
const apps = examples().map(withSource);

for (const [page, items] of [['packages', packages], ['examples', apps]]) {
  test(page + ' lists every sample and introduces the first without JavaScript', () => {
    const html = readFileSync(join(root, page + '.html'), 'utf8');
    const choices = html.match(/<div id="choices">(.*?)<\/div>/s)[1];
    assert.equal(choices.match(/<a /g)?.length, items.length);
    for (const item of items) {
      assert.equal(item.sample, '/samples/' + page + '/' + item.slug + '.ubi');
      assert.ok(choices.includes(`<a href="${item.sample}">${item.name}</a>`), item.name);
    }
    const [first] = items;
    assert.ok(html.includes(first.description));
    assert.ok(html.includes(`<a href="${first.sample}">Open main.ubi</a>`));
  });
}

const module = new WebAssembly.Module(readFileSync(join(root, 'playground.wasm')));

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

test('chained calls, inferred lambdas and callback fields run in the browser', () => {
  assert.deepEqual(invoke('export fn main() List<int> = [1, 2, 3].filter(n => n > 1).map(n => n * 2)').result, [4, 6]);
  const field = 'record Ops { map: fn(int) -> int } export fn main() int { let o = Ops { map: (n: int) => n + 1 }; o.map(1) }';
  assert.equal(invoke(field).result, 2);
});

test('Option propagation, Unicode search and strict ISO dates', () => {
  const source = readFileSync(new URL('../../tests/fixtures/option_dates.ubi', import.meta.url), 'utf8')
    .replace('./date.ubi', '@ubi/date');
  assert.deepEqual(invoke(source).result, true);
  for (const invalid of [
    'fn f(x: Option<int>) int = x?',
    'fn f(x: Option<int>) Result<int,string> = Result.Ok(x?)',
    'fn f(x: Result<int,string>) Option<int> = Option.Some(x?)',
    'fn f(x: Option<int>) Option<int> { let g = () => x?; Option.Some(g()) }',
  ]) {
    const { errors } = invoke(invalid + '\nexport fn main() int = 0');
    assert.ok(errors.some(e => e.code === 'UBI0033' && e.offset === invalid.indexOf('?')), invalid);
  }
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

test('package browser matches the bundled manifests and runs each example', () => {
  const run = projectRunner();
  const manifests = [
    'std/date',
    'std/forms',
    'std/net',
    'std/pattern',
    'std/router',
    'std/state',
    'ubi-ui/packages/ubi-ui',
  ].map((dir) =>
    JSON.parse(readFileSync(new URL('../../' + dir + '/ubi.package.json', import.meta.url))),
  );
  assert.deepEqual(
    packages.map((item) => item.name),
    manifests.map((item) => item.name),
  );
  const expected = {
    date: '2028-02-29',
    forms: { tag: 'Ok', values: ['Ada'] },
    pattern: { tag: 'Some', value: true },
    router: { tag: 'Some', value: 'Profile' },
    state: { tag: 'Some', value: 'First draft' },
  };
  for (const [i, item] of packages.entries()) {
    assert.equal(item.version, manifests[i].version);
    if (item.generator) assert.ok(manifests[i].generators[item.generator]);
    const data = run({ files: { 'main.ubi': item.source }, preview: item.slug === 'ui' });
    if (item.slug === 'ui') {
      assert.equal(data.model, 0);
      validateView(data.view);
    } else if (item.slug === 'http') {
      assert.equal(data.echo, true);
      assert.equal(
        outputText(data),
        '200 OK\nPOST https://example.invalid/flights\n{"Content-Type":"application/json"}\n{"pilot":"Ada"}',
      );
      const edited = run({ files: { 'main.ubi': item.source.replace('Ada', 'Mia') } });
      assert.match(outputText(edited), /Mia/);
    } else assert.deepEqual(data.result, expected[item.slug]);
  }
});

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

test('example apps handle live events in the playground', () => {
  const run = projectRunner();
  for (const { source } of apps) {
    validateView(run({ preview: true, files: { 'main.ubi': source } }).view);
  }
  function open(slug) {
    const { source } = apps.find((app) => app.slug === slug);
    let data = run({ preview: true, files: { 'main.ubi': source } });
    validateView(data.view);
    return (action, tag = 'Activate', ...args) => {
      const event = { tag, values: [{ tag: action, values: [] }, ...args] };
      data = run({ model: data.model, event });
      validateView(data.view);
      return data;
    };
  }

  const pack = open('packing');
  pack('Charger', 'Toggle', true);
  assert.match(JSON.stringify(pack('Jacket', 'Toggle', true).view), /Ready for takeoff/);
  const budget = open('budget');
  assert.deepEqual(budget('Needs', 'Select', '99').model, { needs: 80, savings: 20 });
  const write = open('writer');
  assert.match(JSON.stringify(write('Write', 'Input', 'a'.repeat(281)).view), /1 over limit/);
  assert.equal(write('Clear').model, '');
  const cards = open('cards');
  assert.match(JSON.stringify(cards('Flip').view), /Good morning/);
  for (let i = 0; i < 4; i++) assert.equal(cards('Next').model.index, (i + 1) % 4);
  const score = open('score');
  for (let i = 0; i < 10; i++) {
    score('Blue');
    score('Red');
  }
  assert.doesNotMatch(JSON.stringify(score('Blue').view), /Blue wins/);
  assert.match(JSON.stringify(score('Blue').view), /Blue wins/);
  assert.deepEqual(score('Red').model, { a: 12, b: 10 });
  assert.deepEqual(score('Restart').model, { a: 0, b: 0 });
});

test('runaway recursion and loops stop with a clear message', () => {
  const depth = 'fn depth(n: int) -> int { if (n == 0) { 0 } else { 1 + depth(n - 1) } }';
  assert.equal(invoke(depth + 'export fn main() -> int { depth(30) }').result, 30);
  assert.match(
    invoke(depth + 'export fn main() -> int { depth(40) }').error,
    /Too many nested calls \(limit 32\)/,
  );
  assert.match(
    invoke('export fn main() -> unit { while (true) {} }').error,
    /Work limit reached \(1000000 steps\)/,
  );
});
