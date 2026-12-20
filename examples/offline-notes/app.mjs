import {add, load, save, sync} from "./.ubi-build/main.mjs";
import {createAsyncStorageCapability, createFetchCapability} from "./.ubi-build/.ubi-host.mjs";
import {openStorageDatabase, createIndexedDBStorage} from "./indexeddb.mjs";
import {runJob} from "./jobs.mjs";

const form = document.querySelector("form");
const field = form.querySelector("textarea");
const status = document.querySelector("output");
const button = document.querySelector("#sync");
const locked = fn => navigator.locks.request("field-notes", fn);
const show = notes => document.querySelector("ol").replaceChildren(...notes.slice().reverse().map(note => {
  const row = document.createElement("li");
  row.textContent = note.text;
  return row;
}));
function unwrap(result) {
  if (result.tag !== "Ok") throw Error("Storage unavailable");
  return result.values[0];
}

async function start() {
  const db = await openStorageDatabase("field-notes");
  const store = createIndexedDBStorage(createAsyncStorageCapability, db, "local");
  const read = async () => unwrap(await load(store)).value ?? [];
  const write = async notes => {
    unwrap(await save(store, JSON.stringify(notes)));
    show(notes);
  };
  show(await read());
  const client = createFetchCapability({origins:[location.origin], timeoutMs:5000});
  async function refresh() {
    if (button.disabled) return;
    button.disabled = true;
    try {
      const before = JSON.stringify(await read());
      const result = await sync(client, location.origin + "/notes", before);
      if (result.tag === "Err") {
        status.value = result.values[0].tag === "Transport" ? "Offline · saved here" : "Sync rejected · saved here";
        return;
      }
      await locked(async () => {
        if (JSON.stringify(await read()) !== before) return;
        const notes = unwrap(result);
        if (JSON.stringify(notes) !== before) await write(notes);
        else show(notes);
        status.value = "Synced · " + notes.length + " / 100";
      });
    } catch {
      status.value = "Sync failed · try again";
    } finally {
      button.disabled = false;
    }
  }
  form.onsubmit = async event => {
    event.preventDefault();
    const text = field.value;
    const submit = form.querySelector("button");
    submit.disabled = true;
    try {
      await locked(async () => {
        const notes = await read();
        const next = add(JSON.stringify(notes), crypto.randomUUID(), text);
        if (next.length === notes.length) {
          status.value = notes.length >= 100 ? "Notebook full" : "Enter a note";
          return;
        }
        await write(next);
        if (field.value === text) field.value = "";
        status.value = "Saved here · sync pending";
      });
    } catch {
      status.value = "Could not save · keep your draft";
    } finally {
      submit.disabled = false;
    }
  };
  button.disabled = form.querySelector("button").disabled = false;
  button.onclick = refresh;
  window.addEventListener("online", refresh);
  return runJob(refresh, {intervalMs:15000});
}

navigator.serviceWorker.register("/sw.js").catch(() => {
  console.warn("Offline reload unavailable");
});
start().catch(() => { status.value = "Cannot open local notes"; });
