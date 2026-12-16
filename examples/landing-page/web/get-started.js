import { feedback } from './site.js';
import { highlight } from './highlight.js';

const $ = (selector) => document.querySelector(selector);
const guide = $('#guide');
const links = [...guide.querySelectorAll('[data-os]')];
const steps = [...guide.querySelectorAll('ol > li')];
const platform = navigator.userAgentData?.platform || navigator.platform;
const detected = /^Mac/i.test(platform) ? 'macos' : /^Linux/i.test(platform) ? 'linux' : 'windows';
let storageKey;
let done = new Set();

function progress() {
  const count = done.size;
  $('#count-done').textContent = count === steps.length ? 'All done!' : count + ' of ' + steps.length;
  $('progress').value = count;
  $('.flight').style.setProperty('--progress', count / steps.length);
  for (const step of steps) {
    const complete = done.has(step.id);
    const button = step.querySelector('.complete');
    button.setAttribute('aria-pressed', String(complete));
    button.textContent = complete ? 'Completed' : 'Mark complete';
    button.setAttribute('aria-label', button.textContent + ' · ' + step.querySelector('h3').textContent);
    $('#steps a[href="#' + step.id + '"]').classList.toggle('done', complete);
  }
}

for (const [i, step] of steps.entries()) {
  const title = step.querySelector('h3').textContent;
  const link = document.createElement('a');
  link.href = '#' + step.id;
  link.dataset.number = i + 1;
  link.textContent = title;
  $('#steps').append(link);
  const button = document.createElement('button');
  button.className = 'complete';
  button.onclick = () => {
    if (done.has(step.id)) done.delete(step.id);
    else done.add(step.id);
    progress();
    feedback(button, { scale: [0.95, 1.03, 1] });
    try {
      localStorage.setItem(storageKey, JSON.stringify([...done]));
    } catch {
      // Progress works in memory when browser storage is unavailable.
    }
  };
  step.append(button);
}

function selectOS() {
  const requested = new URLSearchParams(location.search).get('os');
  const selected =
    links.find((link) => link.dataset.os === requested) ||
    links.find((link) => link.dataset.os === detected);
  const os = selected.dataset.os;
  if (guide.dataset.system === os) return;
  guide.dataset.system = os;
  for (const link of links) {
    if (link === selected) link.setAttribute('aria-current', 'true');
    else link.removeAttribute('aria-current');
  }
  for (const block of guide.querySelectorAll('[data-for]'))
    block.hidden = !block.dataset.for.split(' ').includes(os);
  for (const shell of guide.querySelectorAll('.shell'))
    shell.textContent = os === 'windows' ? 'PowerShell' : 'Terminal';
  $('#os-name').textContent = selected.textContent;
  storageKey = 'ubi:get-started:' + os;
  done = new Set();
  try {
    const saved = JSON.parse(localStorage.getItem(storageKey));
    if (Array.isArray(saved))
      done = new Set(steps.map((step) => step.id).filter((id) => saved.includes(id)));
  } catch {
    // Ignore invalid or unavailable local progress.
  }
  progress();
  feedback($('#tools'), { opacity: [0.45, 1], translate: ['0 5px', '0 0'] });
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
