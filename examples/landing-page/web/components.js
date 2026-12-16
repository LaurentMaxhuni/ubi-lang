import { feedback } from './site.js';
import catalog from './catalog.js';
import { highlight } from './highlight.js';
import { createRuntime } from './runtime.js';

const $ = (selector) => document.querySelector(selector);
const choices = $('#choices');
const filter = $('#filter');
const browse = $('#browse');
const sample = $('#sample');
const message = $('#message');
const compact = matchMedia('(max-width: 900px)');
const groups = new Map();
for (const item of catalog) {
  if (!groups.has(item.category)) groups.set(item.category, []);
  groups.get(item.category).push(item);
}
const ordered = [...groups.values()].flat();
let current;

function expand(open) {
  browse.setAttribute('aria-expanded', String(open));
  if (open) filter.focus({ preventScroll: true });
}
browse.onclick = () => expand(browse.getAttribute('aria-expanded') !== 'true');
compact.onchange = () => expand(false);
document.addEventListener('click', (event) => {
  if (!event.target.closest('aside')) expand(false);
});
document.addEventListener('keydown', (event) => {
  if (event.target.closest('#sample') || event.ctrlKey || event.metaKey || event.altKey) return;
  if (event.key === '/' && event.target !== filter) {
    event.preventDefault();
    if (compact.matches) browse.scrollIntoView({ block: 'nearest' });
    expand(true);
    filter.select();
  }
  if (event.key === 'Escape' && event.target.closest('aside')) {
    if (filter.value) {
      filter.value = '';
      list();
      filter.focus();
    } else if (compact.matches) {
      expand(false);
      browse.focus();
    }
  }
});
filter.onkeydown = (event) => {
  const first = choices.querySelector('a');
  if (event.key === 'Enter') first?.click();
  if (event.key === 'ArrowDown' && first) {
    event.preventDefault();
    first.focus();
  }
};
filter.oninput = list;
function list() {
  const query = filter.value
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]/g, '');
  choices.replaceChildren();
  let count = 0;
  for (const [category, items] of groups) {
    const matches = items.filter((item) =>
      (item.name + ' ' + category + ' ' + item.slug)
        .toLowerCase()
        .replace(/[^a-z0-9]/g, '')
        .includes(query),
    );
    if (!matches.length) continue;
    const label = document.createElement('strong');
    label.textContent = category;
    choices.append(label);
    for (const item of matches) {
      const link = document.createElement('a');
      link.href = '#' + item.slug;
      link.textContent = item.name;
      choices.append(link);
      count++;
    }
  }
  $('#count').textContent = count
    ? count + ' component' + (count === 1 ? '' : 's')
    : 'No matches. Try “Button” or “Input”.';
  markCurrent();
}
function markCurrent() {
  choices.querySelector('[aria-current]')?.removeAttribute('aria-current');
  const selected = choices.querySelector('a[href="#' + current.slug + '"]');
  if (!selected) return;
  selected.setAttribute('aria-current', 'location');
  const top = selected.offsetTop;
  if (top < choices.scrollTop || top + selected.offsetHeight > choices.scrollTop + choices.clientHeight)
    choices.scrollTop = top - choices.clientHeight / 3;
}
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
function adjacent(link, item, before) {
  link.href = '#' + item.slug;
  link.textContent = before ? '← ' + item.name : item.name + ' →';
}
function select() {
  current =
    catalog.find((item) => item.slug === location.hash.slice(1)) ??
    catalog.find((item) => item.slug === 'button');
  document.title = current.name + ' · Ubi UI';
  $('#category').textContent = current.category;
  $('#title').textContent = current.name;
  $('#description').textContent = current.description;
  $('#keyboard').textContent = current.keyboard;
  $('#edit').href = '/playground.html?component=' + encodeURIComponent(current.slug);
  const code = $('.source code');
  code.textContent = current.source;
  highlight(code);
  $('.source pre').scrollTo(0, 0);
  $('.copy').textContent = 'Copy';
  $('#params').replaceChildren();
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
  const index = ordered.indexOf(current);
  adjacent($('#previous'), ordered.at(index - 1), true);
  adjacent($('#next'), ordered[(index + 1) % ordered.length], false);
  markCurrent();
  preview();
}
window.addEventListener('hashchange', select);
document.querySelector('.explorer').addEventListener('click', (event) => {
  const link = event.target.closest('#choices a,.adjacent a');
  if (!link || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
  event.preventDefault();
  expand(false);
  if (location.hash !== link.hash) history.pushState(null, '', link.hash);
  select();
  if (compact.matches || $('#detail').getBoundingClientRect().top < 0)
    $('#detail').scrollIntoView({ block: 'start' });
  if (compact.matches || link.closest('.adjacent')) $('#detail').focus({ preventScroll: true });
});
select();
list();
