import { feedback } from './site.js';
import { packages, outputText } from './packages-data.js';
import { explorer } from './explorer.js';
import { createRuntime } from './runtime.js';

const $ = (selector) => document.querySelector(selector);
const sample = $('#sample');
const message = $('#message');
let current;
function fail(text) {
  runtime.cancel();
  message.hidden = false;
  sample.hidden = true;
  message.textContent = text;
}
const runtime = createRuntime(
  sample,
  (data, updating) => {
    if (data.error || data.errors) return fail(data.error ?? data.errors[0].message);
    if (data.view) {
      message.hidden = true;
      sample.hidden = false;
      try {
        runtime.present(data);
      } catch (error) {
        return fail(error.message);
      }
    } else message.textContent = outputText(data);
    if (!updating) feedback(data.view ? sample : message, { opacity: [0.4, 1] });
  },
  fail,
  true,
);

function run() {
  runtime.cancel();
  sample.hidden = true;
  message.hidden = false;
  message.textContent = 'Running example…';
  runtime.send({ files: { 'main.ubi': current.source }, preview: current.slug === 'ui' });
}
$('#restart').onclick = run;

function render(item) {
  current = item;
  $('#category').textContent = item.category + ' · v' + item.version;
  $('.install code').textContent = 'ubi add ' + item.name;
  $('#usage').textContent = item.usage;
  $('#output-label').textContent =
    item.slug === 'http'
      ? 'Local HTTP echo · no network'
      : item.slug === 'ui'
        ? 'Live preview'
        : 'Output';
  $('#restart').textContent = item.slug === 'ui' ? 'Reset' : 'Run again';
  $('#api-title').textContent = item.slug === 'ui' ? 'In this example' : 'API';
  for (const [signature, description] of item.api) {
    const row = document.createElement('div');
    const name = document.createElement('dt');
    const code = document.createElement('code');
    code.textContent = signature;
    name.append(code);
    const text = document.createElement('dd');
    text.textContent = description;
    row.append(name, text);
    $('#params').append(row);
  }
  const related = $('#related');
  related.replaceChildren();
  if (item.generator) {
    const command = document.createElement('code');
    command.textContent = 'ubi generate ' + item.generator;
    related.append('After installation, run ', command, ' in your project to generate an example. ');
  }
  const more = document.createElement('a');
  more.href = item.slug === 'ui' ? '/components.html' : '/docs.html#packages';
  more.textContent = item.slug === 'ui' ? 'Explore all components →' : 'Package guide →';
  related.append(more);
  run();
}

function icon(link, item) {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(ns, 'path');
  path.setAttribute('d', item.icon);
  svg.append(path);
  link.prepend(svg);
}
explorer(packages, 'package', 'date', render, icon);
