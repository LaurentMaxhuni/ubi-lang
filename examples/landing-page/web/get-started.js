import { setup, updateProgress } from '/__ubi/modules/src/get_started.mjs';
import { feedback } from './site.js';
import { highlight } from './highlight.js';

const $ = (selector) => document.querySelector(selector);
const guide = $('#guide');
const links = guide.querySelectorAll('[data-os]');
const steps = [...guide.querySelectorAll('ol > li')];
const ids = JSON.stringify(steps.map((step) => step.id));
const platform = navigator.userAgentData?.platform || navigator.platform;
let storageKey, saved;

function progress(toggle = '') {
  const { done, label } = updateProgress(ids, saved, toggle);
  saved = JSON.stringify(done);
  $('#count-done').textContent = label;
  $('progress').value = done.length;
  $('.flight').style.setProperty('--progress', done.length / steps.length);
  for (const step of steps) {
    const complete = done.includes(step.id);
    const button = step.querySelector('.complete');
    button.setAttribute('aria-pressed', String(complete));
    button.textContent = complete ? 'Completed' : 'Mark complete';
    button.setAttribute('aria-label', button.textContent + ' · ' + step.querySelector('h3').textContent);
    $('#steps a[href="#' + step.id + '"]').classList.toggle('done', complete);
  }
}

for (const [i, step] of steps.entries()) {
  $('#steps a[href="#' + step.id + '"]').dataset.number = i + 1;
  const button = step.querySelector('.complete');
  button.onclick = () => {
    progress(step.id);
    feedback(button, { scale: [0.95, 1.03, 1] });
    try {
      localStorage.setItem(storageKey, saved);
    } catch {
      // Storage is optional.
    }
  };
}

function selectOS() {
  const { os, name, shell } = setup(new URLSearchParams(location.search).get('os') ?? '', platform);
  if (guide.dataset.system === os) return;
  guide.dataset.system = os;
  for (const link of links) {
    if (link.dataset.os === os) link.setAttribute('aria-current', 'true');
    else link.removeAttribute('aria-current');
  }
  for (const block of guide.querySelectorAll('[data-for]'))
    block.hidden = !block.dataset.for.split(' ').includes(os);
  for (const label of guide.querySelectorAll('.shell')) label.textContent = shell;
  $('#os-name').textContent = name;
  storageKey = 'ubi:get-started:' + os;
  saved = '[]';
  try {
    const stored = localStorage.getItem(storageKey);
    if (stored && stored.length < 1024) {
      const values = JSON.parse(stored);
      if (Array.isArray(values))
        saved = JSON.stringify(values.filter((id) => steps.some((s) => s.id === id)));
    }
  } catch {
    // Ignore invalid or unavailable local progress.
  }
  progress();
  feedback($('#install'), { opacity: [0.45, 1], translate: ['0 5px', '0 0'] });
}

for (const link of links) {
  link.onclick = (event) => {
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    if (location.href !== link.href) history.pushState(null, '', link.href);
    selectOS();
  };
}
window.addEventListener('popstate', selectOS);
highlight($('code.ubi'));
selectOS();
