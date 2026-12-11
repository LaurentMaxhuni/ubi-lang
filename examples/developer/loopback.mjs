import {createServer} from "node:http";
import {once} from "node:events";
import {saveItem,readItem} from "./.ubi-build/lib.mjs";
import {createFetchCapability} from "./.ubi-build/.ubi-host.mjs";

const server = createServer(async (req, res) => {
  let body = "";
  for await (const chunk of req) body += chunk;
  res.writeHead(201, {"Content-Type":"application/json"});
  res.end(body);
});
server.listen(0, "127.0.0.1");
try {
  await once(server, "listening");
  const origin = "http://127.0.0.1:" + server.address().port;
  const client = createFetchCapability({origins:[origin]});
  const result = await saveItem(client, origin + "/items", JSON.stringify({name:"Tea",quantity:3}));
  if (result.tag !== "Ok") throw new Error(JSON.stringify(result));
  const [status, , text] = result.values[0];
  console.log(status, readItem(text));
} finally {
  server.close();
}
