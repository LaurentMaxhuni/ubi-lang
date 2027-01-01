import { highlight } from './highlight.js';
import './site.js';
import { startExamples } from './docs-run.js';

// Links into the old single page now open the page that covers the topic.
const moved = {
  install: 'first-program', functions: 'functions', records: 'records', control: 'control-flow',
  errors: 'errors', async: 'services', playground: 'playground', testing: 'modules-and-tests',
  packages: 'packages', ui: 'app-setup', agents: 'ai-agents', build: 'commands', 'first-app': 'app-setup',
};
if (location.pathname.replace(/\.html$/, '') === '/docs' && Object.hasOwn(moved, location.hash.slice(1))) {
  location.replace('/docs/' + moved[location.hash.slice(1)] + '.html');
}

const topics = [...document.querySelectorAll('.topic')];
const contents = document.querySelector('#contents');
const browse = document.querySelector('#browse');
const dialog = document.querySelector('dialog');
const search = dialog.querySelector('input');
const matches = document.querySelector('#matches');

for (const code of document.querySelectorAll('.source[data-file$=".ubi"] code')) highlight(code);
startExamples();
for (const topic of topics) topic.tabIndex = -1;

// Bring the current page into view when the sidebar is taller than the window.
const here = contents.querySelector('[aria-current="page"]');
const aside = contents.closest('aside');
if (here) aside.scrollTop = here.offsetTop - aside.clientHeight / 3;

const sections = [...contents.querySelectorAll('#sections a')];
let active;
function selectTopic() {
  const atEnd = scrollY + innerHeight >= document.documentElement.scrollHeight - 2;
  const current = atEnd
    ? topics.at(-1)
    : topics.findLast((topic) => topic.getBoundingClientRect().top <= 165) || topics[0];
  if (active === current) return;
  active = current;
  for (const link of sections) {
    if (link.hash === '#' + current.id) link.setAttribute('aria-current', 'location');
    else link.removeAttribute('aria-current');
  }
}
if (topics.length) {
  selectTopic();
  window.addEventListener('scroll', selectTopic, { passive: true });
}
function expand(open) {
  browse.setAttribute('aria-expanded', String(open));
}
browse.onclick = () => expand(browse.getAttribute('aria-expanded') !== 'true');
contents.onclick = (event) => {
  if (event.target.closest('a')) expand(false);
};
document.addEventListener('click', (event) => {
  if (!event.target.closest('aside')) expand(false);
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && browse.getAttribute('aria-expanded') === 'true') {
    expand(false);
    browse.focus();
  }
  if (event.key === '/' && !dialog.open && !event.target.isContentEditable && !event.ctrlKey && !event.metaKey && !event.altKey) {
    event.preventDefault();
    openSearch();
  }
});


// The first search reads every page once and indexes it by section.
let index;
async function readPages() {
  const pages = [...contents.querySelectorAll(':scope > a')].map((link) => link.pathname);
  const found = await Promise.all(
    pages.map(async (path) => {
      const response = await fetch(path);
      if (!response.ok) throw new Error(path + ' returned ' + response.status);
      const page = new DOMParser().parseFromString(await response.text(), 'text/html');
      const name = page.querySelector('h1').textContent;
      return [...page.querySelectorAll('.topic, article > ol > li')].map((topic) => {
        const lines = [...topic.querySelectorAll('h2,h3,p,li,td,pre')]
          .flatMap((node) => node.textContent.split('\n'))
          .map((line) => line.trim());
        const title = topic.querySelector('h2,h3').textContent;
        return { url: path + '#' + topic.id, name, title, lines, text: (name + ' ' + lines.join(' ')).toLowerCase() };
      });
    }),
  );
  return found.flat();
}
function score(item, query) {
  const title = item.title.toLowerCase();
  return Number(title.includes(query)) * 2 + Number(item.name.toLowerCase().includes(query));
}
function renderResults() {
  if (!index) return;
  const query = search.value.trim().toLowerCase();
  matches.replaceChildren();
  matches.scrollTop = 0;
  if (!query) {
    matches.textContent = 'Search every page, for example “tests”, “lists” or “save”.';
    return;
  }
  const words = query.split(/\s+/);
  const found = index.filter((item) => words.every((word) => item.text.includes(word)));
  found.sort((a, b) => score(b, query) - score(a, query));
  for (const item of found.slice(0, 30)) {
    const link = document.createElement('a');
    link.href = item.url;
    link.textContent = item.title;
    const page = document.createElement('small');
    page.textContent = item.name;
    link.append(page);
    const line = item.lines.find((line) => line.toLowerCase().includes(words[0]));
    if (line && line !== item.title) {
      const offset = line.toLowerCase().indexOf(words[0]);
      const start = Math.max(0, line.lastIndexOf(' ', offset - 30) + 1);
      const snippet = document.createElement('span');
      snippet.textContent =
        (start ? '…' : '') + line.slice(start, start + 105) + (line.length > start + 105 ? '…' : '');
      link.append(snippet);
    }
    matches.append(link);
  }
  if (!found.length) matches.textContent = 'No matches. Try “tests”, “packages” or “async”.';
}
async function openSearch() {
  expand(false);
  search.value = '';
  matches.textContent = 'Loading…';
  dialog.showModal();
  search.focus();
  try {
    index ??= await readPages();
    renderResults();
  } catch {
    matches.textContent = 'Could not load the pages. Check your connection, then open search again.';
  }
}
document.querySelector('#search').onclick = openSearch;
dialog.querySelector('button').onclick = () => dialog.close();
search.oninput = renderResults;
dialog.querySelector('form').onsubmit = (event) => {
  event.preventDefault();
  matches.querySelector('a')?.click();
};
dialog.onclick = (event) => {
  if (event.target.closest('a') || event.target === dialog) dialog.close();
};
dialog.onkeydown = (event) => {
  if (!['ArrowDown', 'ArrowUp'].includes(event.key)) return;
  event.preventDefault();
  const items = [search, ...matches.querySelectorAll('a')];
  const next = items.indexOf(document.activeElement) + (event.key === 'ArrowDown' ? 1 : -1);
  items[(next + items.length) % items.length].focus();
};
