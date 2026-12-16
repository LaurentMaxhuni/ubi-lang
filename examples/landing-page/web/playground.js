import { feedback } from './site.js';

const $ = (selector) => document.querySelector(selector);
const editor = $('#editor');
const example = $('#example');
const result = $('#result');
const run = $('#run');
const format = $('#format');
const copy = $('#copy-result');
const samples = {
  'Hello, Ubi': `fn greet(name: string) string {
    f"Hello, {name}!"
}

export fn main() string {
    let name = "Ubi"
    greet(name)
}`,
  'Balloon flight': `fn altitude(heat: int) int {
    if heat < 0 { 0 } else {
        if heat > 100 { 1200 } else { heat * 12 }
    }
}

export fn main() string {
    let metres = altitude(55)
    f"Flying at {metres} m"
}`,
  'Lists and loops': `export fn main() int {
    var total = 0
    for n in [2, 3, 5, 7, 11] {
        total = total + n
    }
    total
}`,
  Records: `export record Flight {
    pilot: string,
    height: int,
}

export fn main() Flight {
    Flight { pilot: "Ada", height: 660 }
}`,
  'Error handling': `fn validate(heat: int) Result<int, string> {
    if heat > 100 { fail "Too hot" }
    Result.Ok(heat)
}

export fn main() int {
    try validate(120) catch reason { 0 }
}`,
};
const drafts = new Map();
let key,
  worker,
  timeout,
  busy = false;
let revealOutput = false;
let lastOutput = '';
function save() {
  drafts.set(key, editor.value);
  try {
    localStorage.setItem('ubi:code:' + key, editor.value);
    $('#saved').textContent = 'Saved locally';
  } catch {
    $('#saved').textContent = 'In this tab only';
  }
}
function load() {
  key = example.value;
  let source = drafts.get(key);
  try {
    source ??= localStorage.getItem('ubi:code:' + key);
    localStorage.setItem('ubi:example', key);
  } catch {
    /* In-memory drafts still work. */
  }
  editor.value = source ?? samples[key];
  $('#saved').textContent = source == null ? 'Example' : 'Draft';
  editor.setSelectionRange(0, 0);
  editor.scrollTop = editor.scrollLeft = 0;
  render();
  show('Ready', 'Run main.ubi to see its return value.');
}
function cursor() {
  const before = editor.value.slice(0, editor.selectionStart);
  $('#cursor').textContent =
    'Ln ' + before.split('\n').length + '  ·  Col ' + (before.length - before.lastIndexOf('\n'));
}
function syncScroll() {
  $('#highlight').scrollTo(editor.scrollLeft, editor.scrollTop);
  $('.numbers').scrollTop = editor.scrollTop;
}
function render() {
  const code = editor.value;
  const parts = code.split(
    /(\/\/[^\n]*|f?"(?:[^"\\\n]|\\.)*"|\b(?:export|fn|let|var|for|in|if|else|record|type|enum|match|try|catch|fail|and|or|not|true|false|int|bool|string|float|Result|Option|[A-Z]\w*|\d+)\b)/g,
  );
  const fragment = document.createDocumentFragment();
  parts.forEach((token, index) => {
    if (index % 2 === 0) {
      fragment.append(token);
      return;
    }
    const span = document.createElement('span');
    span.className = token.startsWith('//')
      ? 'comment'
      : /^(f?"|\d)/.test(token)
        ? 'literal'
        : /^(int|bool|string|float|[A-Z])/.test(token)
          ? 'type'
          : 'keyword';
    span.textContent = token;
    fragment.append(span);
  });
  fragment.append('\n');
  $('#highlight').replaceChildren(fragment);
  $('.numbers').textContent = code
    .split('\n')
    .map((_, i) => i + 1)
    .join('\n');
  $('#reset').disabled = code === samples[key] || busy;
  syncScroll();
  cursor();
}
function show(state, text, elapsed) {
  $('#state').textContent = state;
  $('#state').dataset.state = state;
  $('#timing').textContent = elapsed == null ? 'WebAssembly' : elapsed.toFixed(1) + ' ms';
  result.textContent = text;
  result.scrollTop = 0;
  lastOutput = text;
  copy.disabled = !['Success', 'Error'].includes(state);
}
function lock(value) {
  busy = value;
  example.disabled = format.disabled = editor.readOnly = value;
  $('#reset').disabled = value || editor.value === samples[key];
  run.classList.toggle('busy', value);
  run.querySelector('strong').textContent = value ? 'Stop' : 'Run';
  run.title = value ? 'Stop execution' : 'Run (Ctrl or Command + Enter)';
}
function stop(message) {
  clearTimeout(timeout);
  worker?.terminate();
  worker = null;
  lock(false);
  show('Stopped', message);
}
function finish({ data }) {
  clearTimeout(timeout);
  lock(false);
  if (data.errors?.length) {
    show('Error', '', data.elapsed);
    const bytes = new TextEncoder().encode(editor.value);
    for (const error of data.errors) {
      const prefix = new TextDecoder().decode(bytes.subarray(0, error.offset));
      const line = prefix.split('\n').length;
      const button = document.createElement('button');
      button.textContent = 'Line ' + line + ' · ' + error.code + '\n' + error.message;
      button.onclick = () => {
        editor.focus();
        editor.setSelectionRange(prefix.length, prefix.length);
        editor.scrollTop = Math.max(0, (line - 3) * parseFloat(getComputedStyle(editor).lineHeight));
        cursor();
      };
      result.append(button);
      lastOutput += button.textContent + '\n';
    }
  } else if (data.error) {
    const hint = /unknown export|native calls require/.test(data.error)
      ? '\n\nDefine a pure, synchronous export fn main() with no arguments.'
      : '';
    show('Error', data.error + hint, data.elapsed);
  } else if (data.formatted !== undefined) {
    if (data.formatted.length > 65536) {
      show('Error', 'Formatted file is too long.');
      return;
    }
    editor.value = data.formatted;
    save();
    render();
    show('Ready', 'Formatted main.ubi. Run to see the result.');
  } else {
    show(
      'Success',
      typeof data.result === 'string' ? data.result || '""' : JSON.stringify(data.result, null, 2),
      data.elapsed,
    );
  }
  feedback(result, { opacity: [0.45, 1], translate: ['0 4px', '0 0'] });
  if (revealOutput && result.getBoundingClientRect().top > innerHeight - 100) {
    $('.console').scrollIntoView({ block: 'nearest' });
  }
}
function execute(formatOnly = false, automatic = false) {
  if (busy) return stop('Execution stopped.');
  revealOutput = !automatic;
  lock(true);
  show('Running', formatOnly ? 'Formatting…' : 'Running main.ubi…');
  try {
    worker ??= new Worker('/runner.js');
    worker.onmessage = finish;
    worker.onerror = () => stop('The browser worker could not run. Retry or reload this page.');
    timeout = setTimeout(() => stop('Stopped after 8 seconds. Try a smaller program.'), 8000);
    worker.postMessage({ source: editor.value, format: formatOnly });
  } catch {
    stop('This browser could not start a worker.');
  }
}
run.onclick = () => execute();
format.onclick = () => execute(true);
editor.oninput = () => {
  save();
  render();
  show('Ready', 'Code changed. Run again to update the output.');
};
editor.onscroll = syncScroll;
editor.addEventListener('selectionchange', cursor);
document.addEventListener('keydown', (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
    event.preventDefault();
    if (!event.repeat) execute();
  }
});
$('#reset').onclick = () => {
  if (!confirm('Replace the current draft with the original example?')) return;
  editor.value = samples[key];
  editor.oninput();
  editor.focus();
};
$('#download').onclick = () => {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([editor.value], { type: 'text/plain' }));
  link.download = 'main.ubi';
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
};
copy.onclick = async () => {
  try {
    await navigator.clipboard.writeText(lastOutput);
    copy.textContent = 'Copied';
    setTimeout(() => (copy.textContent = 'Copy output'), 1600);
  } catch {
    getSelection().selectAllChildren(result);
    copy.textContent = 'Copy manually';
    setTimeout(() => (copy.textContent = 'Copy output'), 2000);
  }
};
for (const name of Object.keys(samples)) example.add(new Option(name, name));
try {
  const previous = localStorage.getItem('ubi:example');
  if (Object.hasOwn(samples, previous)) example.value = previous;
} catch {
  /* Storage is optional. */
}
example.onchange = load;
load();
if (editor.value === samples[key]) execute(false, true);
