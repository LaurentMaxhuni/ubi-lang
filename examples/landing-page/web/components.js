import './site.js';
import { installThemeEditor } from './theme-editor.mjs';
import { explorer } from './explorer.js';
import { createRuntime } from './runtime.js';

const $ = (selector) => document.querySelector(selector);
const apps = document.body.classList.contains('examples');
let catalog;
if (apps) {
  const { examples } = await import('/__ubi/modules/src/main.mjs');
  const { loadSample } = await import('./samples.js');
  catalog = await Promise.all(examples().map(loadSample));
} else {
  catalog = (await import('./catalog.js')).default;
}
const sample = $('#sample');
const message = $('#message');
let current, themeEditor;
function fail(text) {
  runtime.cancel();
  message.textContent = text;
  message.hidden = false;
  sample.hidden = true;
}
const runtime = createRuntime(
  sample,
  (data) => {
    if (!data.view)
      return fail(data.error ?? data.errors?.[0]?.message ?? 'Unable to render this component.');
    try {
      message.hidden = true;
      sample.hidden = false;
      runtime.present(data);
    } catch (error) {
      fail(error.message);
    }
  },
  fail,
  true,
  () => themeEditor?.mode(),
);

if (!apps) themeEditor = installThemeEditor(sample, runtime.refreshTheme);

function preview() {
  if (!current.source) return fail('Could not load ' + current.sample);
  runtime.cancel();
  message.hidden = false;
  message.textContent = 'Loading example…';
  sample.hidden = true;
  runtime.send({ files: { 'main.ubi': current.source }, preview: true });
}
$('#restart').onclick = preview;
explorer(catalog, apps ? 'example' : 'component', apps ? null : 'button', (item) => {
  current = item;
  $('#category').textContent = current.category;
  preview();
  if (apps) return;
  $('#keyboard').textContent = current.keyboard;
  for (const prop of current.props) {
    const row = document.createElement('div');
    const name = document.createElement('dt');
    const type = document.createElement('code');
    const description = document.createElement('dd');
    type.textContent = prop.type;
    name.append(prop.name, ' ', type);
    description.textContent = prop.description;
    row.append(name, description);
    $('#params').append(row);
  }
});
