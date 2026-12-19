import assert from "node:assert/strict";
import * as app from "./.ubi-build/main.mjs";
import * as host from "./.ubi-build/.ubi-host.mjs";

assert.equal(app.main(), true);
const item = {id:7, name:"Tea"};
const ok = value => ({tag:"Ok",values:[value]});
const json = value => JSON.stringify(ok(value));
let status = 201;
const http = host.createHttpCapability(async () => assert.fail(), {
  request: async (method,url,headers,body) => {
    assert.equal(JSON.parse(headers).Accept,"application/json");
    if(method === "GET") {
      assert.equal(url,"https://example.test/items/7");
      assert.equal(body,"");
    } else {
      assert.equal(method,"POST");
      assert.equal(url,"https://example.test/items");
      assert.equal(JSON.parse(headers)["Content-Type"],"application/json");
      assert.deepEqual(JSON.parse(body),{name:"Tea"});
    }
    return json([status,"{}",JSON.stringify(item)]);
  }
});
assert.deepEqual(await app.create(http),ok(item));
status=404;
assert.deepEqual(await app.fetch(http),{tag:"Err",values:[{tag:"Status",values:[404]}]});
const controller = new AbortController();
controller.abort();
const cancelled = host.createHttpCapability(async () => assert.fail(), {signal:controller.signal});
assert.equal((await app.fetch(cancelled)).values[0].values[0].tag,"Cancelled");
assert.equal(await app.wasCancelled(cancelled),true);

let saved;
function set(key,body) {
  assert.equal(key,"item");
  assert.deepEqual(JSON.parse(body),item);
  saved=body;
  return json(null);
}
function get(key) {
  assert.equal(key,"item");
  return json({tag:"Some",value:saved});
}
const expected = ok({tag:"Some",value:item});
assert.deepEqual(app.local(host.createStorageCapability({get,set,remove:assert.fail})),expected);
const store=host.createAsyncStorageCapability({
  get:async key=>get(key),set:async (key,body)=>set(key,body),remove:assert.fail
});
assert.deepEqual(await app.cache(store),expected);
