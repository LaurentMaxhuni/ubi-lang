import {spawn} from "node:child_process";
import {once} from "node:events";
import {connect} from "node:net";
import assert from "node:assert/strict";
import {createInterface} from "node:readline";

// The client uses Node for testing. The server gets an empty executable search path.
const child = spawn(process.argv[2], [...process.argv.slice(3), "--port", "0", "--shutdown-stdin"],
  {env: {...process.env, PATH:""},stdio:["pipe","pipe","inherit"]});
const closed = once(child,"close");
const timer = setTimeout(()=>child.kill(),15000);
try {
  const [line] = await Promise.race([once(createInterface({input:child.stdout}),"line"),closed]);
  const url = new URL(line.split(" ").at(-1));
  const socket = connect(Number(url.port),url.hostname);
  await once(socket,"connect");
  const body = '{"title":"drain","done":false}';
  socket.write("PUT /tasks/1 HTTP/1.1\r\nHost: " + url.host + "\r\nExpect: 100-continue\r\nContent-Type: application/json\r\nContent-Length: " + body.length + "\r\n\r\n");
  const [ready] = await once(socket,"data");
  assert.match(ready.toString(),/100 Continue/i);
  child.stdin.end();
  await new Promise(resolve=>setTimeout(resolve,100));
  socket.write(body);
  let response = "";
  for await (const data of socket) response += data;
  assert.match(response,/HTTP\/1.1 200/);
  assert.deepEqual(JSON.parse(response.split("\r\n\r\n")[1]), JSON.parse(body));
  assert.equal((await closed)[0],0);
} finally {
  clearTimeout(timer);
  child.kill();
}
