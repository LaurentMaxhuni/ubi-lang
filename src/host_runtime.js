const capabilities = new WeakMap();

function register(kind, operations, signal) {
  const token = Object.freeze(Object.create(null));
  capabilities.set(token, { kind, operations, signal });
  return token;
}

export function createConsoleCapability(write) {
  if (typeof write !== "function") throw new TypeError("Console adapter requires write callback");
  return register("console", { consoleLog: write });
}

export function createStorageCapability(adapter) {
  const { get, set, remove } = adapter;
  if ([get, set, remove].some(callback => typeof callback !== "function")) {
    throw new TypeError("Storage adapter requires get, set, remove callbacks");
  }
  return register("storage", { storageGet: get, storageSet: set, storageRemove: remove });
}

export function createAsyncStorageCapability(adapter, { signal } = {}) {
  const { get, set, remove } = adapter;
  if ([get, set, remove].some(callback => typeof callback !== "function")) {
    throw new TypeError("Async storage adapter requires get, set, remove callbacks");
  }
  return register("storage", { storageGetAsync: get, storageSetAsync: set, storageRemoveAsync: remove }, signal);
}

export function createHttpCapability(get, { signal, request } = {}) {
  if (typeof get !== "function") throw new TypeError("HTTP adapter requires get callback");
  if (request !== undefined && typeof request !== "function") throw new TypeError("Invalid HTTP request callback");
  const httpRequest = request ?? (async () => JSON.stringify({
    tag:"Err", values:[{tag:"Failure", values:["HTTP request adapter unavailable"]}]
  }));
  return register("http", { httpGet: get, httpRequest }, signal);
}

export function isCapability(value, kind) {
  return capabilities.get(value)?.kind === kind;
}

export function callHost(name, args, decode, makeEnum) {
  const capability = capabilities.get(args[0]);
  const callback = capability?.operations[name];
  if (!callback) throw new TypeError("Invalid Ubi capability");
  let response;
  try {
    response = callback(...args.slice(1));
  } catch {
    throw Object.freeze({ code: "UBI-R0004", message: "Unexpected trusted adapter fault" });
  }
  try {
    return decode(response);
  } catch (error) {
    // Exhausted stack space says nothing about the response. The export
    // boundary reports it as a call limit fault.
    const message = String(error?.message);
    if (["Too many nested calls", "Maximum call stack", "too much recursion"].some(text => message.startsWith(text))) throw error;
    return makeEnum("Err", [makeEnum("Decode", ["Malformed host response"])]);
  }
}

export async function callHostAsync(name, args, decode, makeEnum) {
  const capability = capabilities.get(args[0]);
  const callback = capability?.operations[name];
  if (!callback) throw new TypeError("Invalid Ubi capability");
  const signal = capability.signal;
  const cancelled = () => makeEnum("Err", [makeEnum("Cancelled", ["Host operation cancelled"])]);
  if (signal?.aborted) return cancelled();
  let abort;
  try {
    const pending = new Promise((resolve, reject) => {
      let completed = false;
      const finish = (action, value) => {
        if (completed) return;
        completed = true;
        action(value);
      };
      abort = () => finish(resolve, { cancelled: true });
      signal?.addEventListener("abort", abort, { once: true });
      if (signal?.aborted) { abort(); return; }
      let response;
      try {
        response = callback(...args.slice(1), signal);
        if (!response || typeof response.then !== "function") throw new TypeError("Async adapter must return a Promise");
        Promise.resolve(response).then(
          value => finish(resolve, { value }),
          () => finish(reject, Object.freeze({ code: "UBI-R0004", message: "Unexpected trusted adapter fault" }))
        );
      } catch {
        finish(reject, Object.freeze({ code: "UBI-R0004", message: "Unexpected trusted adapter fault" }));
      }
    });
    const response = await pending;
    if (response.cancelled) return cancelled();
    try {
      return decode(response.value);
    } catch {
      return makeEnum("Err", [makeEnum("Decode", ["Malformed host response"])]);
    }
  } finally {
    if (abort) signal?.removeEventListener("abort", abort);
  }
}

// Host opt-in only. Never derive allowed origins from a Ubi request.
export function createFetchCapability({origins, signal, timeoutMs = 10000, maxBytes = 4194304}) {
  if (!Array.isArray(origins) || !origins.length ||
      !Number.isSafeInteger(maxBytes) || maxBytes < 1 || maxBytes > 4194304 ||
      !Number.isSafeInteger(timeoutMs) || timeoutMs < 1 || timeoutMs > 2147483647)
    throw new TypeError("Invalid Fetch capability limits or origins");
  const allowed = new Set(origins.map(origin => {
    const url = new URL(origin);
    if (!["https:", "http:"].includes(url.protocol) || url.href !== url.origin + "/")
      throw new TypeError("Expected HTTP(S) origin only");
    return url.origin;
  }));
  const failure = message => JSON.stringify({tag:"Err", values:[{tag:"Failure", values:[message]}]});
  async function request(method, address, headersJson, body, signal, textOnly = false) {
    const controller = new AbortController();
    const abort = () => controller.abort();
    const timer = setTimeout(abort, timeoutMs);
    signal?.addEventListener("abort", abort, {once:true});
    try {
      const url = new URL(address);
      if (!allowed.has(url.origin) || !["https:", "http:"].includes(url.protocol) ||
          url.username || url.password || !["GET","HEAD","POST","PUT","PATCH","DELETE","OPTIONS"].includes(method))
        return failure("HTTP destination or method denied");
      if (headersJson.length > 65536 || body.length > maxBytes ||
          new TextEncoder().encode(body).length > maxBytes ||
          (body && (method === "GET" || method === "HEAD"))) return failure("Invalid HTTP body or header size");
      const fields = JSON.parse(headersJson);
      if (!fields || typeof fields !== "object" || Array.isArray(fields)) return failure("Invalid HTTP headers");
      const headers = new Headers();
      for (const [name,value] of Object.entries(fields)) {
        if (typeof value !== "string" || /^(?:host|cookie2?|content-length|transfer-encoding|connection|upgrade|expect|trailer|te|origin|referer|forwarded|via|proxy-.*|sec-.*|x-forwarded-.*)$/i.test(name))
          return failure("Invalid HTTP header");
        headers.set(name,value);
      }
      const response = await fetch(url, {method, headers, body:body || undefined, signal:controller.signal,
        credentials:"omit", redirect:"error", referrerPolicy:"no-referrer"});
      let bytes = 0, text = "";
      const decoder = new TextDecoder();
      if (response.body) {
        const reader = response.body.getReader();
        try {
          for (;;) {
            const chunk = await reader.read();
            if (chunk.done) break;
            bytes += chunk.value.byteLength;
            if (bytes > maxBytes) {
              controller.abort();
              reader.cancel().catch(() => {});
              return failure("HTTP response too large");
            }
            text += decoder.decode(chunk.value, {stream:true});
          }
          text += decoder.decode();
        } finally { reader.releaseLock(); }
      }
      const metadata = Object.fromEntries(response.headers);
      delete metadata["set-cookie"];
      const value = textOnly ? text : [response.status, JSON.stringify(metadata), text];
      return JSON.stringify({tag:"Ok", values:[value]});
    } catch {
      return failure(controller.signal.aborted ? "HTTP request aborted" : "HTTP request failed");
    } finally {
      clearTimeout(timer);
      signal?.removeEventListener("abort", abort);
    }
  }
  return createHttpCapability((url, signal) => request("GET", url, "{}", "", signal, true), {request, signal});
}
