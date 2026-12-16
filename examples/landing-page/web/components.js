import { feedback } from './site.js';
import catalog from './catalog.js';
import { explorer } from './explorer.js';
import { createRuntime } from './runtime.js';

const $ = (selector) => document.querySelector(selector);
const sample = $('#sample');
const message = $('#message');
let current;
function fail(text) {
  runtime.cancel();
  message.textContent = text;
  message.hidden = false;
  sample.hidden = true;
}
const runtime = createRuntime(
  sample,
  (data, updating) => {
    if (!data.view)
      return fail(data.error ?? data.errors?.[0]?.message ?? 'Unable to render this component.');
    try {
      message.hidden = true;
      sample.hidden = false;
      runtime.present(data);
      if (!updating) feedback(sample, { opacity: [0.5, 1] });
    } catch (error) {
      fail(error.message);
    }
  },
  fail,
  true,
);

function preview() {
  runtime.cancel();
  message.hidden = false;
  message.textContent = 'Loading example…';
  sample.hidden = true;
  runtime.send({ files: { 'main.ubi': current.source }, preview: true });
}
$('#restart').onclick = preview;
explorer(catalog, 'component', 'button', (item) => {
  current = item;
  $('#category').textContent = current.category;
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
  preview();
});
