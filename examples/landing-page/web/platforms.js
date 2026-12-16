import { selectTarget } from '/__ubi/modules/src/platforms.mjs';
import { feedback } from './site.js';

const guide = document.querySelector('#guide');
const links = guide.querySelectorAll('.switcher a, .systems a');

function showTarget() {
  const { target, system, label, title, folder } = selectTarget(location.hash.slice(1));
  guide.dataset.target = target;
  document.querySelector('#platform').textContent = label;
  document.querySelector('#folder').textContent = folder;
  document.title = title;
  for (const link of links) {
    const active = link.hash === '#' + target || (target === 'mobile' && link.hash === '#' + system);
    if (active) link.setAttribute('aria-current', 'location');
    else link.removeAttribute('aria-current');
  }
  for (const part of guide.querySelectorAll('[data-on]')) {
    const targets = part.dataset.on.split(' ');
    part.hidden = !(targets.includes(target) || (target === 'mobile' && targets.includes(system)));
  }
  feedback(guide.querySelector('.layout'), { opacity: [0.65, 1], translate: ['0 5px', '0 0'] });
}

window.addEventListener('hashchange', () => {
  if (location.hash !== '#top' && location.hash !== '#guide') showTarget();
});
showTarget();
