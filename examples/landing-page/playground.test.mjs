import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';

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
