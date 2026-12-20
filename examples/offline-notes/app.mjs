import {add, edit, removeNote, load, save, sync} from "./.ubi-build/main.mjs";
import {createAsyncStorageCapability, createFetchCapability} from "./.ubi-build/.ubi-host.mjs";
import {openStorageDatabase, createIndexedDBStorage} from "./indexeddb.mjs";
import {runJob} from "./jobs.mjs";

const form = document.querySelector("form");
const field = form.querySelector("textarea");
const status = document.querySelector("output");
const button = document.querySelector("#sync");
const locked = fn => navigator.locks.request("field-notes", fn);
const submit = form.querySelector("button");
const cancel = document.querySelector("#cancel");
let editing;
function compose(note) {
  editing = note;
  field.value = note?.text ?? "";
  submit.textContent = note ? "Save changes" : "Save note";
  cancel.hidden = !note;
  field.setAttribute("aria-label", note ? "Edit note" : "New note");
  field.focus();
}
cancel.onclick = () => compose();
const active = notes => notes.filter(n => n.text);
let discard;
const search = document.querySelector("#search");
let snapshot = [];
search.oninput = () => show(snapshot);
function show(notes) {
  snapshot = notes;
  const terms = search.value.toLowerCase().split(/\s+/).filter(Boolean);
  const hits = active(notes).filter(n => terms.every(t => n.text.toLowerCase().includes(t)));
  document.querySelector("#matches").textContent = terms.length ? "Matches · " + hits.length : "";
  document.querySelector("ol").replaceChildren(...hits.reverse().map(note => {
    const row = document.createElement("li");
    const body = document.createElement("div");
    body.textContent = note.text;
    const change = document.createElement("button");
    change.textContent = "Edit";
    change.onclick = () => {
      if (!submit.disabled && (!field.value || confirm("Replace your draft?"))) compose(note);
    };
    const remove = document.createElement("button");
    remove.textContent = "Delete";
    remove.onclick = () => discard(note);
    row.append(body, change, remove);
    return row;
  }));
}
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
  discard = async note => {
    if (!confirm("Delete this note on all synced devices?")) return;
    try {
      await locked(async () => {
        const notes = await read();
        if (!notes.some(n => n.id === note.id && n.rev === note.rev && n.text === note.text)) {
          show(notes);
          status.value = "Note changed · review before deleting";
          return;
        }
        await write(removeNote(JSON.stringify(notes), note.id));
        if (editing?.id === note.id) compose();
        status.value = "Deleted here · sync pending";
      });
    } catch {
      status.value = "Could not delete note";
    }
  };
  show(await read());
  const download = document.querySelector("#export");
  const upload = document.querySelector("#import");
  download.disabled = upload.disabled = false;
  download.onclick = async () => {
    try {
      const texts = active(await read()).map(n => n.text);
      const blob = new Blob([JSON.stringify(texts, null, 2)], {type:"application/json"});
      const link = document.createElement("a");
      link.href = URL.createObjectURL(blob);
      link.download = "field-notes.json";
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 30000);
    } catch {
      status.value = "Could not export notes";
    }
  };
  upload.onchange = async () => {
    const file = upload.files[0];
    if (!file) return;
    upload.disabled = true;
    try {
      if (file.size > 350000) throw Error();
      const texts = JSON.parse(new TextDecoder("utf-8", {fatal:true}).decode(await file.arrayBuffer()));
      if (!Array.isArray(texts) || !texts.length || texts.length > 100 ||
          !texts.every(t => typeof t === "string" && t.isWellFormed() && t.trim() &&
            !t.includes("\0") && t.length <= 500)) throw Error();
      await locked(async () => {
        const notes = await read();
        if (active(notes).length + texts.length > 100 || notes.length + texts.length > 1000) {
          status.value = "Not enough room · nothing imported";
          return;
        }
        const added = texts.map(text => ({id:crypto.randomUUID(), text:text.trim(), rev:0}));
        await write(notes.concat(added));
        status.value = "Imported " + added.length + " · sync pending";
      });
    } catch {
      status.value = "Import failed · check JSON and storage";
    } finally {
      upload.value = "";
      upload.disabled = false;
    }
  };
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
        status.value = "Synced · " + active(notes).length + " / 100";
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
    const original = editing;
    submit.disabled = true;
    try {
      await locked(async () => {
        const notes = await read();
        if (original && !notes.some(n => n.id === original.id && n.rev === original.rev && n.text === original.text)) {
          status.value = "Note changed · copy your draft and reopen";
          show(notes);
          return;
        }
        const next = original ? edit(JSON.stringify(notes), original.id, text)
          : add(JSON.stringify(notes), crypto.randomUUID(), text);
        if (original && !text.trim()) { status.value = "Enter a note"; return; }
        if (!original && next.length === notes.length) {
          status.value = notes.length >= 100 ? "Notebook full" : "Enter a note";
          return;
        }
        await write(next);
        if (editing === original && field.value === text) compose();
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
