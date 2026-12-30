import { highlight } from './highlight.js';
import { outputText } from './samples.js';

let worker, timer, settle;

// A new run replaces one that is still going, such as an endless loop.
function run(files) {
  settle?.({ error: 'Stopped.' });
  return new Promise((resolve) => {
    settle = (data, broken = true) => {
      clearTimeout(timer);
      settle = undefined;
      if (broken) {
        worker?.terminate();
        worker = undefined;
      }
      resolve(data);
    };
    worker ??= new Worker('/runner.js');
    worker.onmessage = ({ data }) => settle?.(data, false);
    worker.onerror = () => settle?.({ error: 'Could not start Ubi in this browser.' });
    timer = setTimeout(() => settle?.({ error: 'Stopped after 8 seconds.' }), 8000);
    worker.postMessage({ files });
  });
}

export function describe(data, files) {
  if (!data.errors?.length) return data.error ?? outputText(data);
  return data.errors
    .map(({ code, message, file, offset }) => {
      const name = file || 'main.ubi';
      const before = new TextDecoder()
        .decode(new TextEncoder().encode(files[name] ?? '').subarray(0, offset))
        .split('\n');
      return `[error ${code}]\n${message}\n  --> ${name}:${before.length}:${[...before.at(-1)].length + 1}`;
    })
    .join('\n\n');
}

// The browser build of Ubi can't start an async main yet.
export const runnable = (source) => !/^export async fn main\b/m.test(source);

const code = (block) => block.querySelector('code');

// Each result block belongs to the main.ubi above it. The program also gets the latest
// version of every other file shown before it, as the page asks the reader to save them.
export function startExamples() {
  const blocks = [...document.querySelectorAll('.source')];
  for (const [place, output] of blocks.entries()) {
    if (!['output', 'error'].includes(output.dataset.kind)) continue;
    const earlier = blocks.slice(0, place).filter((block) => block.dataset.kind === 'file');
    const program = earlier.findLast((block) => block.dataset.file === 'main.ubi');
    if (!runnable(code(program).textContent)) continue;
    const button = document.createElement('button');
    button.className = 'copy run';
    button.textContent = 'Run';
    program.querySelector('.copy').before(button);
    output.setAttribute('aria-live', 'polite');
    const start = async () => {
      const files = {};
      for (const block of earlier) files[block.dataset.file] = code(block).textContent;
      button.disabled = true;
      button.textContent = 'Running…';
      const data = await run(files);
      const failed = Boolean(data.error || data.errors?.length);
      code(output).textContent = describe(data, files);
      output.dataset.kind = failed ? 'error' : 'output';
      output.querySelector('.bar span').textContent = failed ? 'Error' : 'Output';
      button.disabled = false;
      button.textContent = 'Run';
    };
    button.onclick = start;
    for (const block of earlier.slice(earlier.findLastIndex((item) => item === program))) makeEditable(block, start);
  }
}

function makeEditable(block, start) {
  const editor = code(block);
  try {
    editor.contentEditable = 'plaintext-only';
  } catch {
    return; // This browser can't edit plain text, so the example stays read-only.
  }
  block.querySelector('pre').removeAttribute('tabindex');
  editor.spellcheck = false;
  editor.setAttribute('role', 'textbox');
  editor.setAttribute('aria-multiline', 'true');
  editor.setAttribute('aria-label', block.dataset.file + ', editable');
  editor.addEventListener('blur', () => highlight(editor));
  editor.addEventListener('keydown', (event) => {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      start();
    }
    if (event.key === 'Escape') editor.blur();
  });
}
