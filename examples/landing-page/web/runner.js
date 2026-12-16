// A preview keeps the checked program in the worker until the next build.
let compiled, api;
self.onmessage = async ({ data }) => {
  const { format, source, ...request } = data;
  const bytes = new TextEncoder().encode(format ? source : JSON.stringify(request));
  if (bytes.length > (format ? 65536 : 2 * 1024 * 1024)) {
    self.postMessage({
      error: format ? 'The file exceeds 64 KiB.' : 'The project request exceeds 2 MiB.',
    });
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
    if (!request.event) api = new WebAssembly.Instance(compiled).exports;
    const address = api.reserve(bytes.length);
    new Uint8Array(api.memory.buffer, address, bytes.length).set(bytes);
    const length = format ? api.execute(true) : api.run_project();
    if (length > 1024 * 1024) {
      self.postMessage({ error: 'Output exceeds 1 MiB. Return a smaller value.' });
      return;
    }
    const json = new TextDecoder().decode(new Uint8Array(api.memory.buffer, api.output(), length));
    self.postMessage({ ...JSON.parse(json), format, elapsed: performance.now() - start });
  } catch {
    self.postMessage({
      error: 'Ubi execution stopped unexpectedly. Try a smaller program or reduce recursion.',
    });
  }
};
