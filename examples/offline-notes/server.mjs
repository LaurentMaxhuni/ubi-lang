import {createServer} from "node:http";
import {readFile} from "node:fs/promises";
import {DatabaseSync} from "node:sqlite";

const files = new Map([
  ["/", "index.html"], ["/app.mjs", "app.mjs"], ["/sw.js", "sw.js"],
  ["/indexeddb.mjs", "../../std/storage/indexeddb.mjs"],
  ["/jobs.mjs", "../../std/background/jobs.mjs"]
]);
for (const path of ["main.mjs", ".ubi-host.mjs", "ubi_modules/@ubi/http/lib.mjs", "ubi_modules/@ubi/storage/lib.mjs"])
  files.set("/.ubi-build/" + path.replace("@", "%40"), ".ubi-build/" + path);

const db = new DatabaseSync(process.argv.includes("--memory") ? ":memory:" : new URL("notes.db", import.meta.url));
db.exec("CREATE TABLE IF NOT EXISTS notes (id TEXT PRIMARY KEY, text TEXT NOT NULL)");
const insert = db.prepare("INSERT INTO notes VALUES (?,?) ON CONFLICT(id) DO NOTHING");
const all = db.prepare("SELECT id,text FROM notes ORDER BY rowid");

function merge(notes) {
  if (!Array.isArray(notes) || notes.length > 100 || !notes.every(note =>
    typeof note?.id === "string" && /^[a-f0-9-]{36}$/.test(note.id) &&
    typeof note.text === "string" && note.text.isWellFormed() && !note.text.includes("\0") &&
    note.text.trim() && note.text.length <= 500)) throw Error("Invalid notes");
  db.exec("BEGIN IMMEDIATE");
  try {
    for (const {id,text} of notes) insert.run(id,text);
    const rows = all.all();
    if (rows.length > 100 || !notes.every(n => rows.some(r => r.id === n.id && r.text === n.text)))
      throw Error("Conflict");
    db.exec("COMMIT");
    return rows;
  } catch (error) {
    db.exec("ROLLBACK");
    throw error;
  }
}

const server = createServer(async (req, res) => {
  const host = "127.0.0.1:" + server.address().port;
  res.setHeader("Cache-Control", "no-store");
  res.setHeader("Content-Security-Policy", "default-src 'self'; style-src 'unsafe-inline'; frame-ancestors 'none'");
  if (req.headers.host !== host) return res.writeHead(403).end();
  try {
    if (req.method === "GET" && files.has(req.url)) {
      const file = await readFile(new URL(files.get(req.url), import.meta.url));
      res.setHeader("Content-Type", req.url === "/" ? "text/html; charset=utf-8" : "text/javascript");
      return res.end(file);
    }
    if (req.method !== "POST" || req.url !== "/notes") return res.writeHead(404).end();
    if (req.headers.origin !== "http://" + host || req.headers["content-type"] !== "application/json")
      return res.writeHead(403).end();
    let body = "";
    req.setEncoding("utf8");
    for await (const part of req) {
      body += part;
      if (body.length > 350000) return res.writeHead(413).end();
    }
    res.setHeader("Content-Type", "application/json");
    res.end(JSON.stringify(merge(JSON.parse(body))));
  } catch {
    res.writeHead(400).end();
  }
});
server.listen(process.argv.includes("--memory") ? 0 : 8787, "127.0.0.1", () =>
  console.log("http://127.0.0.1:" + server.address().port));
