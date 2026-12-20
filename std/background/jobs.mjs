// Await each run before scheduling the next. Abort also reaches the host task.
export function sleep(ms, signal) {
  if (!Number.isInteger(ms) || ms < 0 || ms > 2147483647)
    throw new RangeError("Invalid delay");
  return new Promise((resolve, reject) => {
    signal?.throwIfAborted();
    const timer = setTimeout(() => {
      signal?.removeEventListener("abort", abort);
      resolve();
    }, ms);
    function abort() {
      clearTimeout(timer);
      reject(signal.reason);
    }
    signal?.addEventListener("abort", abort, {once:true});
  });
}

export async function runJob(task, {
  signal, delayMs = 0, intervalMs, retries = 0, retryMs = 1000,
  retryIf = () => false
} = {}) {
  if (typeof task !== "function" || typeof retryIf !== "function" ||
      !Number.isSafeInteger(retries) || retries < 0 ||
      [intervalMs, retryMs].some(ms => ms !== undefined &&
        (!Number.isInteger(ms) || ms < 1 || ms > 2147483647)))
    throw new TypeError("Invalid job options");
  await sleep(delayMs, signal);
  for (;;) {
    for (let attempt = 0; ; attempt++) {
      signal?.throwIfAborted();
      const result = await task(signal);
      signal?.throwIfAborted();
      if (!retryIf(result)) {
        if (intervalMs === undefined) return result;
        break;
      }
      if (attempt >= retries) return result;
      await sleep(retryMs, signal);
    }
    await sleep(intervalMs, signal);
  }
}
