import './site.js';

const topics = [...document.querySelectorAll('.topic')];
const contents = document.querySelector('#contents');
const browse = document.querySelector('#browse');
const dialog = document.querySelector('dialog');
const search = dialog.querySelector('input');
const matches = document.querySelector('#matches');
const title = (topic) => topic.querySelector('h2').textContent;

// Highlight only the examples, preserving the exact text for Copy.
for (const code of document.querySelectorAll('.source code')) {
  if (!code.closest('.source').querySelector('.bar').textContent.includes('.ubi')) continue;
  const tokens = code.textContent.split(
    /(f?"[^"]*"|\b(?:export|fn|async|await|if|else|let|var|for|in|record|import|from|try|catch|fail|and|or|int|bool|string|Result|Flight|\d+)\b)/g,
  );
  code.replaceChildren(
    ...tokens.map((token, i) => {
      if (i % 2 === 0) return token;
      const tag = document.createElement(
        /^(int|bool|string|Result|Flight)$/.test(token) ? 'i' : /["0-9]/.test(token) ? 'em' : 'b',
      );
      tag.textContent = token;
      return tag;
    }),
  );
}
function linkFor(topic) {
  const link = document.createElement('a');
  link.href = '#' + topic.id;
  link.textContent = title(topic);
  return link;
}
let group;
for (const topic of topics) {
  if (group !== topic.dataset.group) {
    group = topic.dataset.group;
    const heading = document.createElement('strong');
    heading.textContent = group;
    contents.append(heading);
  }
  contents.append(linkFor(topic));
  topic.tabIndex = -1;
}
let active;
function selectTopic() {
  const atEnd = scrollY + innerHeight >= document.documentElement.scrollHeight - 2;
  const current = atEnd
    ? topics.at(-1)
    : topics.findLast((topic) => topic.getBoundingClientRect().top <= 165) || topics[0];
  if (active === current) return;
  active = current;
  for (const link of contents.querySelectorAll('a')) {
    if (link.hash === '#' + current.id) link.setAttribute('aria-current', 'location');
    else link.removeAttribute('aria-current');
  }
}
selectTopic();
window.addEventListener('scroll', selectTopic, { passive: true });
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
  if (event.key === '/' && !dialog.open && !event.ctrlKey && !event.metaKey && !event.altKey) {
    event.preventDefault();
    openSearch();
  }
});

const index = topics.map((topic) => {
  const lines = [...topic.querySelectorAll('h2,p,li,dt,dd,pre')]
    .flatMap((node) => node.textContent.split('\n'))
    .map((line) => line.trim());
  return { topic, lines, text: lines.join(' ').toLowerCase() };
});
function renderResults() {
  const query = search.value.trim().toLowerCase();
  matches.replaceChildren();
  const found = index.filter((item) => query.split(/\s+/).every((word) => item.text.includes(word)));
  found.sort(
    (a, b) =>
      Number(title(b.topic).toLowerCase().includes(query)) -
      Number(title(a.topic).toLowerCase().includes(query)),
  );
  for (const { topic, lines } of found) {
    const link = linkFor(topic);
    const description = document.createElement('small');
    description.textContent = topic.dataset.group;
    link.append(description);
    if (query && !title(topic).toLowerCase().includes(query)) {
      const word = query.split(/\s+/)[0];
      const line = lines.find((line) => line.toLowerCase().includes(word));
      const offset = line.toLowerCase().indexOf(word);
      const start = Math.max(0, line.lastIndexOf(' ', offset - 30) + 1);
      const snippet = document.createElement('span');
      snippet.textContent =
        (start ? '…' : '') + line.slice(start, start + 105) + (line.length > start + 105 ? '…' : '');
      link.append(snippet);
    }
    matches.append(link);
  }
  if (!found.length) matches.textContent = 'No matches. Try “tests”, “packages” or “async”.';
  matches.scrollTop = 0;
}
function openSearch() {
  expand(false);
  search.value = '';
  renderResults();
  dialog.showModal();
  search.focus();
}
document.querySelector('#search').onclick = openSearch;
dialog.querySelector('button').onclick = () => dialog.close();
search.oninput = renderResults;
dialog.querySelector('form').onsubmit = (event) => {
  event.preventDefault();
  matches.querySelector('a')?.click();
};
dialog.onclick = (event) => {
  const link = event.target.closest('a');
  if (link) {
    dialog.close();
    document.getElementById(link.hash.slice(1)).focus({ preventScroll: true });
  } else if (event.target === dialog) dialog.close();
};
dialog.onkeydown = (event) => {
  if (!['ArrowDown', 'ArrowUp'].includes(event.key)) return;
  event.preventDefault();
  const items = [search, ...matches.querySelectorAll('a')];
  const next = items.indexOf(document.activeElement) + (event.key === 'ArrowDown' ? 1 : -1);
  items[(next + items.length) % items.length].focus();
};
