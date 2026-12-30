import { setIcon } from './ubi-ui/icons.mjs';
import { highlight } from './highlight.js';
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

export function explorer(catalog, kind, initial, render) {
  const $ = (selector) => document.querySelector(selector);
  const choices = $('#choices');
  const filter = $('#filter');
  const browse = $('#browse');
  const compact = matchMedia('(max-width: 900px)');
  const groups = new Map();
  for (const item of catalog) {
    const group = kind === 'package' ? '' : item.category;
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group).push(item);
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
    if (event.target.closest('#sample,.theme-tools,.demo-actions') || event.ctrlKey || event.metaKey || event.altKey) return;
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
        [item.name, item.category, item.slug, item.symbols, item.description]
          .join(' ')
          .toLowerCase()
          .replace(/[^a-z0-9]/g, '')
          .includes(query),
      );
      if (!matches.length) continue;
      const label = document.createElement('strong');
      label.textContent = category;
      if (category) choices.append(label);
      for (const item of matches) {
        const link = document.createElement('a');
        link.href = '#' + item.slug;
        link.textContent = item.name;
        if (item.icon) icon(link, item);
        choices.append(link);
        count++;
      }
    }
    $('#count').textContent = count
      ? count + ' ' + kind + (count === 1 ? '' : 's')
      : 'No matches. Try another search.';
    markCurrent();
  }
  function markCurrent() {
    choices.querySelector('[aria-current]')?.removeAttribute('aria-current');
    const selected = choices.querySelector('a[href="#' + current.slug + '"]');
    if (!selected) return;
    selected.setAttribute('aria-current', 'location');
    const top = selected.offsetTop;
    if (
      top < choices.scrollTop ||
      top + selected.offsetHeight > choices.scrollTop + choices.clientHeight
    )
      choices.scrollTop = top - choices.clientHeight / 3;
  }
  function adjacent(link, item, before) {
    link.href = '#' + item.slug;
    link.textContent = before ? '← ' + item.name : item.name + ' →';
  }
  function select() {
    current =
      catalog.find((item) => item.slug === location.hash.slice(1)) ??
      catalog.find((item) => item.slug === initial) ?? catalog[0];
    document.title = current.name + ' · ' + (kind === 'component' ? 'Ubi UI' : 'Ubi ' + kind + 's');
    $('#title').textContent = current.name;
    $('#description').textContent = current.description;
    $('#edit').href = '/playground.html?' + kind + '=' + encodeURIComponent(current.slug);
    for (const button of document.querySelectorAll('.copy')) { button.textContent = 'Copy'; setIcon(button, 'copy', 'start'); }
    const code = $('.source pre code');
    code.textContent = current.source ?? '';
    code.closest('.source').querySelector('.copy').disabled = !current.source;
    highlight(code);
    $('.source pre').scrollTo(0, 0);
    $('#params')?.replaceChildren();
    render(current);
    const index = ordered.indexOf(current);
    adjacent($('#previous'), ordered.at(index - 1), true);
    adjacent($('#next'), ordered[(index + 1) % ordered.length], false);
    markCurrent();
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
}
