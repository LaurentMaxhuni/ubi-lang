import * as board from "../.ubi-build/kanban/main.mjs";
import {mount, validateView} from "../web/renderer.mjs";

const warn = message => { document.querySelector("output").textContent = message; };
const key = "ubi.kanban.v1";
let saved = null;
let writable = true;
function init() {
  try {
    saved = localStorage.getItem(key);
    if (saved !== null) {
      validateView(board.view(saved));
      return JSON.parse(saved);
    }
  } catch {
    writable = false;
    warn("Could not restore saved boards. Changes will stay in memory.");
  }
  return board.init();
}

function update(model, event) {
  const next = board.update(model, event);
  if (writable) {
    const json = JSON.stringify(next);
    validateView(board.view(json));
    try {
      if (localStorage.getItem(key) !== saved) {
        writable = false;
        warn("Boards changed in another tab. Reload to see them. Local changes are unsaved.");
      } else {
        localStorage.setItem(key, json);
        saved = json;
      }
    } catch {
      writable = false;
      warn("Storage unavailable. Changes will stay in memory.");
    }
  }
  return next;
}
mount(document.querySelector("main"), {init, update, view:board.view}, {onError:error => warn(error.message)});
