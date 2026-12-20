import assert from "node:assert/strict";
import {runJob, sleep} from "../../std/background/jobs.mjs";

let calls = 0;
const retry = {retries:2, retryMs:1, retryIf:r => r.tag === "Err"};
const result = await runJob(() => ({tag:++calls < 3 ? "Err" : "Ok"}), retry);
assert.equal(result.tag, "Ok");
assert.equal(calls, 3);
calls = 0;
assert.equal((await runJob(() => ({tag:"Err", n:++calls}), retry)).n, 3);
await assert.rejects(runJob(() => {throw Error("bug")}, retry), /bug/);
await assert.rejects(runJob(() => {}, {intervalMs:0}), TypeError);
const controller = new AbortController();
let active = false;
calls = 0;
await assert.rejects(runJob(async signal => {
  assert.equal(signal, controller.signal);
  assert.equal(active, false);
  active = true;
  await sleep(3, signal);
  active = false;
  if (++calls === 2) controller.abort();
}, {intervalMs:1, signal:controller.signal}), {name:"AbortError"});
assert.equal(calls, 2);
const pending = new AbortController();
const job = runJob(() => assert.fail(), {delayMs:60000, signal:pending.signal});
pending.abort();
await assert.rejects(job, {name:"AbortError"});
