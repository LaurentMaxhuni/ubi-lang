import * as board from "../.ubi-build/kanban/main.mjs";
import {mount} from "../web/renderer.mjs";

const warn = message => { document.querySelector("output").textContent = message; };
mount(document.querySelector("main"), board, {onError:error => warn(error.message)});
