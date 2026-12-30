export async function loadSample(item) {
  try {
    const response = await fetch(item.sample);
    if (response.ok) return { ...item, source: await response.text() };
  } catch {
    // Keep the other examples usable when a file is unavailable.
  }
  return item;
}

export function outputText({ result, echo }) {
  if (echo && result?.tag === 'Ok' && Array.isArray(result.values?.[0])) {
    const [status, , body] = result.values[0];
    try {
      const request = JSON.parse(body);
      return [status + ' OK', request.method + ' ' + request.url, request.headers, request.body].join(
        '\n',
      );
    } catch {
      /* Display other result shapes unchanged. */
    }
  }
  return typeof result === 'string' ? result || '""' : JSON.stringify(result, null, 2);
}
