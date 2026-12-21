import {createServer} from "node:http";
import {pathToFileURL} from "node:url";

process.stdin.once("end", () => process.exit(0));
process.stdin.resume();
const [, entry, port, host, database] = process.argv;
const {handle} = await import(pathToFileURL(entry));
const capabilities = [];
if (host) {
  const {DatabaseSync} = await import("node:sqlite");
  const {createStorageCapability} = await import(pathToFileURL(host));
  capabilities.push(createSqliteStorage(createStorageCapability, new DatabaseSync(database), "api"));
}

const maxBody = 1024 * 1024;
const bodyDecoder = new TextDecoder("utf-8", {fatal: true});
const server = createServer({requestTimeout: 30000, headersTimeout: 10000}, async (req, res) => {
  res.setHeader("X-Content-Type-Options", "nosniff");
  const fail = (status, error) => {
    res.writeHead(status, {"Content-Type": "application/json", Connection: "close"});
    res.end(JSON.stringify({error}));
  };
  const address = server.address();
  const local = ["localhost", "127.0.0.1"].map(h => address.port === 80 ? h : h + ":" + address.port);
  if (!local.includes(req.headers.host) ||
      (req.headers.origin && req.headers.origin !== "http://" + req.headers.host)) {
    return fail(403, "Forbidden");
  }
  let path, query;
  try {
    const [raw, search] = req.url.split(/\?(.*)/s);
    if (!raw.startsWith("/") || req.url.includes("#") || /%2f/i.test(raw)) {
      return fail(400, "Invalid path");
    }
    path = decodeURIComponent(raw);
    query = [...new Map(new URLSearchParams(search))];
  } catch {
    return fail(400, "Invalid path");
  }
  if (Number(req.headers["content-length"]) > maxBody) return fail(413, "Body too large");
  let body;
  try {
    let size = 0;
    const chunks = [];
    for await (const chunk of req.iterator({destroyOnReturn: false})) {
      size += chunk.length;
      if (size > maxBody) return fail(413, "Body too large");
      chunks.push(chunk);
    }
    body = bodyDecoder.decode(Buffer.concat(chunks));
  } catch {
    return fail(400, "Invalid request body");
  }
  try {
    const headers = Object.entries(req.headers).map(([key, value]) => [key, String(value)]);
    const {status, contentType, body: result} = await handle(JSON.stringify({
      method: req.method, path, query, headers, body
    }), ...capabilities);
    if (status < 200 || status > 599 || !["application/json", "text/plain"].includes(contentType)) {
      return fail(500, "Invalid response");
    }
    res.writeHead(status, {"Content-Type": contentType + "; charset=utf-8"});
    res.end([204, 205, 304].includes(status) ? undefined : result);
  } catch {
    fail(500, "Handler failed");
  }
});
server.listen(Number(port), "127.0.0.1", () => {
  console.log("Ubi listening on http://127.0.0.1:" + server.address().port + "/");
});
