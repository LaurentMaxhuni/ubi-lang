import { setIcon } from './ubi-ui/icons.mjs';
import { createRuntime } from './runtime.js';
import { feedback } from './site.js';
import { examples, packages } from '/__ubi/modules/src/main.mjs';
import { loadSample, outputText } from './samples.js';

const $ = (selector) => document.querySelector(selector);
const editor = $('#editor');
const example = $('#example');
const result = $('#result');
const run = $('#run');
const format = $('#format');
const copy = $('#copy-result');
// Wait for template files before attaching handlers that read the active draft.
editor.readOnly = true;
const libraries = packages();
const params = new URLSearchParams(location.search);
const library = libraries.find(item => item.slug === params.get('package'));
const [selectedLibrary, ...apps] = await Promise.all([
  library && loadSample(library),
  ...examples().map(loadSample),
]);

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
const templates = {
  'Ubi UI · Greeting': {
    'main.ubi': `import { View, Event, Prop } from "./ubi_modules/@ubi/ui/core.ubi";
import { window, column, textInput, text } from "@ubi/ui";

export enum Message { Name }
export fn init() string = "Ada"

export fn update(name: string, event: Event<Message>) string {
    match (event) {
        Event.Input(Message.Name, value) => value,
        _ => name
    }
}

export fn view(name: string) View<Message> {
    window("app", [], [
        column("form", [Prop.Width(210)], [
            textInput("name", "Name", name, Message.Name, []),
            text("greeting", f"Hello, {name}!")
        ])
    ])
}`,
  },
  'Ubi UI · Stars': {
    'main.ubi': `import { View, Event, Prop } from "./ubi_modules/@ubi/ui/core.ubi";
import { window, column, row, heading, button } from "@ubi/ui";
import { label } from "./score.ubi";

export enum Message { Add, Clear }

export fn init() int = 0

export fn update(n: int, event: Event<Message>) int {
    match (event) {
        Event.Activate(Message.Add) => n + 1,
        Event.Activate(Message.Clear) => 0,
        _ => n
    }
}

export fn view(n: int) View<Message> {
    window("app", [Prop.Center(true)], [
        column("counter", [Prop.Center(true)], [
            heading("score", label(n), 2),
            row("actions", [Prop.Center(true)], [
                button("add", "Add a star", Message.Add, []),
                button("clear", "Start over", Message.Clear, [])
            ])
        ])
    ])
}`,
    'score.ubi': `export fn label(n: int) string {
    f"Stars: {n}"
}`,
  },
  'Dates · Two files': {
    'main.ubi': `import { leapDay } from "./calendar.ubi";

export fn main() bool = leapDay(2028)`,
    'calendar.ubi': `import { validDate } from "@ubi/date";

export fn leapDay(year: int) bool = validDate(year, 2, 29)`,
  },
};
for (const [name, source] of Object.entries(samples)) templates[name] = { 'main.ubi': source };
const drafts = new Map();
let key, files, active, refresh;
let busy = false,
  live = false;
let revealOutput = false,
  lastOutput = '';
const tabs = $('#tabs'),
  stage = $('#stage'),
  root = $('#mount');
const validName = (name) =>
  name.length <= 96 &&
  /^(?:[a-zA-Z0-9_-]+\/)*[a-zA-Z0-9_-]+\.ubi$/.test(name) &&
  !name.startsWith('ubi_modules/');
function save() {
  files[active] = editor.value;
  drafts.set(key, { files, live });
  try {
    localStorage.setItem('ubi:project:' + key, JSON.stringify({ files, live }));
    $('#saved').textContent = 'Saved locally';
  } catch {
    $('#saved').textContent = 'In this tab only';
  }
}
function openFile(name) {
  active = name;
  editor.value = files[name];
  editor.setAttribute('aria-label', name);
  format.title = 'Format ' + name;
  $('#download').title = 'Download ' + name;
  $('#download').setAttribute('aria-label', 'Download ' + name);
  $('#remove').hidden = name === 'main.ubi';
  tabs.replaceChildren();
  for (const file of Object.keys(files)) {
    const button = document.createElement('button');
    button.textContent = file;
    button.setAttribute('aria-pressed', String(file === active));
    button.onclick = () => {
      if (file !== active) openFile(file);
      editor.focus({ preventScroll: true });
    };
    tabs.append(button);
  }
  const selected = tabs.querySelector('[aria-pressed=true]');
  tabs.scrollLeft = selected.offsetLeft - tabs.offsetLeft - 10;
  editor.setSelectionRange(0, 0);
  editor.scrollTop = editor.scrollLeft = 0;
  render();
}
function load() {
  cancel();
  key = example.value;
  let draft = drafts.get(key);
  try {
    draft ??= JSON.parse(localStorage.getItem('ubi:project:' + key));
    const old = localStorage.getItem('ubi:code:' + key);
    if (!draft && old !== null) draft = { files: { 'main.ubi': old } };
    localStorage.setItem('ubi:example', key);
  } catch {}
  if (
    !draft?.files ||
    !Object.hasOwn(draft.files, 'main.ubi') ||
    Object.keys(draft.files).length > 24 ||
    Object.entries(draft.files).some(([name, text]) => !validName(name) || typeof text !== 'string')
  )
    draft = null;
  files = draft?.files ?? { ...templates[key] };
  const uiExample = key.startsWith('App · ') || key === selectedComponent;
  const linked = uiExample || key === selectedPackage;
  live = linked
    ? uiExample || selectedLibrary?.slug === 'ui'
    : draft
      ? !!draft.live
      : key.startsWith('Ubi UI');
  $('#saved').textContent = draft ? (linked ? 'Draft · Reset for original' : 'Draft') : 'Example';
  openFile('main.ubi');
  mode();
  show('Ready', 'Run main.ubi to see its return value.');
  if (live || !draft || linked) execute(false, true);
}
function mode() {
  copy.hidden = live;
  $('#preview').setAttribute('aria-pressed', String(live));
  $('#output').setAttribute('aria-pressed', String(!live));
}
function changed() {
  cancel();
  save();
  render();
  show('Ready', live ? 'Updating preview…' : 'Code changed. Run again to update the output.');
  if (live) refresh = setTimeout(() => execute(false, true), 420);
}
$('#add').onclick = () => {
  if (Object.keys(files).length >= 24) return alert('Projects support 24 files.');
  let name = prompt('New Ubi file, for example math.ubi or lib/math.ubi')?.trim();
  if (!name) return;
  if (!name.endsWith('.ubi')) name += '.ubi';
  if (!validName(name) || Object.hasOwn(files, name))
    return alert(
      'Choose an unused filename with letters, digits, dashes or underscores. The ubi_modules folder is reserved.',
    );
  files[name] = '';
  openFile(name);
  changed();
  editor.focus();
};
$('#remove').onclick = () => {
  if (active === 'main.ubi' || !confirm('Delete ' + active + ' from this project?')) return;
  delete files[active];
  openFile('main.ubi');
  changed();
};
const catalog = $('#catalog');
$('#packages').onclick = () => catalog.showModal();
for (const { slug: name, symbols, category } of libraries) {
  const button = document.createElement('button');
  const label = document.createElement('strong');
  label.textContent = '@ubi/' + name;
  button.append(label, name === 'http' ? 'Local echo · no network' : category);
  button.onclick = () => {
    const prefix = active.includes('/') ? '../'.repeat(active.split('/').length - 1) : './';
    const lines = ['import { ' + symbols + ' } from "@ubi/' + name + '";'];
    if (name === 'ui')
      lines.unshift('import { View, Event, Prop } from "' + prefix + 'ubi_modules/@ubi/ui/core.ubi";');
    catalog.close();
    const additions = lines.filter(
      (line) => !editor.value.includes(line.split(' from ')[1].slice(0, -1)),
    );
    if (additions.length) {
      editor.setRangeText(additions.join('\n') + '\n', 0, 0, 'end');
      changed();
    } else $('#saved').textContent = 'Already imported';
    editor.focus();
  };
  $('#libraries').append(button);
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
    /(\/\/[^\n]*|f?"(?:[^"\\\n]|\\.)*"|\b(?:import|from|export|fn|let|var|for|in|if|else|record|type|enum|match|try|catch|fail|and|or|not|true|false|int|bool|string|float|Result|Option|[A-Z]\w*|\d+)\b)/g,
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
  $('#reset').disabled = JSON.stringify(files) === JSON.stringify(templates[key]) || editor.readOnly;
  syncScroll();
  cursor();
}
function show(state, text, elapsed) {
  stage.hidden = state !== 'Live';
  result.hidden = state === 'Live';
  $('#state').textContent = state;
  $('#state').dataset.state = state;
  $('#timing').textContent = elapsed == null ? 'WebAssembly' : elapsed.toFixed(1) + ' ms';
  result.textContent = text;
  result.scrollTop = 0;
  lastOutput = text;
  copy.textContent = 'Copy output';
  copy.disabled = !['Success', 'Error'].includes(state);
}
function lock(value, background = false) {
  busy = value;
  editor.readOnly = value && !background;
  for (const id of ['format', 'remove', 'add', 'packages']) $('#' + id).disabled = editor.readOnly;
  tabs.inert = editor.readOnly;
  $('#reset').disabled = editor.readOnly || JSON.stringify(files) === JSON.stringify(templates[key]);
  run.classList.toggle('busy', value);
  run.querySelector('strong').textContent = value ? 'Stop' : 'Run';
  if (!run.querySelector('[data-ubi-icon-slot]')) run.querySelector('[data-ubi-icon]')?.remove();
  setIcon(run, value ? 'square' : 'play', 'start');
  run.title = value ? 'Stop execution' : 'Run (Ctrl or Command + Enter)';
}
function cancel() {
  clearTimeout(refresh);
  runtime.cancel();
  lock(false);
}
function stop(message) {
  cancel();
  show('Stopped', message);
}
const runtime = createRuntime(root, finish, stop);
function finish(data, updating) {
  lock(false);
  if (data.errors?.length) {
    show('Error', '', data.elapsed);
    for (const error of data.errors) {
      const file = error.file === 'format.ubi' && data.format ? active : error.file;
      const source = files[file];
      const prefix = new TextDecoder().decode(
        new TextEncoder().encode(source ?? '').subarray(0, error.offset),
      );
      const line = prefix.split('\n').length;
      const button = document.createElement('button');
      button.textContent = file + ' · Line ' + line + ' · ' + error.code + '\n' + error.message;
      button.disabled = source === undefined;
      button.onclick = () => {
        if (file !== active) openFile(file);
        editor.focus();
        editor.setSelectionRange(prefix.length, prefix.length);
        editor.scrollTop = Math.max(0, (line - 3) * parseFloat(getComputedStyle(editor).lineHeight));
        cursor();
      };
      result.append(button);
      lastOutput += button.textContent + '\n';
    }
  } else if (data.error) {
    cancel();
    const hint = /unknown export|native calls require/.test(data.error)
      ? live
        ? '\n\nUI preview needs init(), view(model) and update(model, event). Try the Stars example.'
        : '\n\nDefine a pure export fn main() or switch to UI preview.'
      : '';
    show('Error', data.error + hint, data.elapsed);
  } else if (data.formatted !== undefined) {
    if (new TextEncoder().encode(data.formatted).length > 65536) {
      show('Error', 'Formatted file is too long.');
      return;
    }
    editor.value = data.formatted;
    changed();
    if (!live) show('Ready', 'Formatted ' + active + '. Run to see the result.');
  } else if (data.view) {
    try {
      show('Live', '', data.elapsed);
      runtime.present(data);
    } catch (error) {
      cancel();
      show('Error', error.message);
    }
  } else {
    show('Success', outputText(data), data.elapsed);
    if (data.echo) $('#timing').textContent = 'Local HTTP echo · no network';
  }
  if (!updating) {
    const panel = stage.hidden ? result : stage;
    feedback(panel, { opacity: [0.45, 1], translate: ['0 4px', '0 0'] });
    if (revealOutput && panel.getBoundingClientRect().top > innerHeight - 100)
      $('.console').scrollIntoView({ block: 'nearest' });
  }
}
function execute(formatOnly = false, automatic = false) {
  if (busy && !automatic) return stop('Execution stopped.');
  cancel();
  revealOutput = !automatic;
  lock(true, automatic);
  show('Running', formatOnly ? 'Formatting…' : live ? 'Building preview…' : 'Running main.ubi…');
  runtime.send(formatOnly ? { source: editor.value, format: true } : { files, preview: live });
}
for (const id of ['output', 'preview']) {
  $('#' + id).onclick = () => {
    if (live === (id === 'preview')) return;
    cancel();
    live = id === 'preview';
    mode();
    save();
    execute();
  };
}
run.onclick = () => execute();
format.onclick = () => execute(true);
editor.oninput = changed;
editor.onscroll = syncScroll;
editor.addEventListener('selectionchange', cursor);
document.addEventListener('keydown', (event) => {
  if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
    event.preventDefault();
    if (!event.repeat) execute();
  }
});
$('#reset').onclick = () => {
  if (!confirm('Replace all files in this project with the original example?')) return;
  files = { ...templates[key] };
  openFile('main.ubi');
  editor.oninput();
  editor.focus();
};
$('#download').onclick = () => {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([editor.value], { type: 'text/plain' }));
  link.download = active.split('/').at(-1);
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
let selectedApp;
for (const app of apps) {
  if (!app.source) continue;
  const name = 'App · ' + app.name;
  templates[name] = { 'main.ubi': app.source };
  if (params.get('example') === app.slug) selectedApp = name;
}
const slug = params.get('component');
const selectedPackage = selectedLibrary?.source && selectedLibrary.name + ' example';
if (selectedPackage) templates[selectedPackage] = { 'main.ubi': selectedLibrary.source };
let selectedComponent;
if (slug) {
  const { default: catalog } = await import('./catalog.js');
  const item = catalog.find((entry) => entry.slug === slug);
  if (item) {
    selectedComponent = 'Ubi UI · ' + item.name + ' example';
    templates[selectedComponent] = { 'main.ubi': item.source };
  }
}
for (const name of Object.keys(templates)) example.add(new Option(name, name));
example.value = 'Ubi UI · Stars';
try {
  const previous = localStorage.getItem('ubi:example');
  if (Object.hasOwn(templates, previous)) example.value = previous;
} catch {
  /* Storage is optional. */
}
const requested = selectedApp || selectedComponent || selectedPackage;
if (requested) example.value = requested;
example.onchange = () => {
  if (selectedApp || slug || selectedLibrary) history.replaceState(null, '', location.pathname);
  load();
};
load();
if ((library && !selectedPackage) || (params.has('example') && !selectedApp))
  stop('Could not load the requested example.');
