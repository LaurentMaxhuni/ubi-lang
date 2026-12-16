// Never evaluate source as JavaScript. Each invocation has its own Wasm memory.
let compiled;
self.onmessage = async ({ data: { source, format } }) => {
  const bytes = new TextEncoder().encode(source);
  if (bytes.length > 65536) {
    self.postMessage({ error: 'The file exceeds the 64 KiB playground limit.' });
    return;
  }
  try {
    compiled ??= await WebAssembly.compileStreaming(fetch('/playground.wasm'));
  } catch {
    self.postMessage({
      error: 'Could not load Ubi. Check your connection and WebAssembly support, then retry.',
    });
    return;
  }
  try {
    const start = performance.now();
    const { exports: api } = new WebAssembly.Instance(compiled);
    const address = api.reserve(bytes.length);
    new Uint8Array(api.memory.buffer, address, bytes.length).set(bytes);
    const length = api.execute(format);
    if (length > 1024 * 1024) {
      self.postMessage({ error: 'Output exceeds 1 MiB. Return a smaller value.' });
      return;
    }
    const json = new TextDecoder().decode(new Uint8Array(api.memory.buffer, api.output(), length));
    self.postMessage({ ...JSON.parse(json), elapsed: performance.now() - start });
  } catch {
    self.postMessage({
      error: 'Ubi execution stopped unexpectedly. Try a smaller program or reduce recursion.',
    });
  }
};
