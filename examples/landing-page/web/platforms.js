import { feedback } from './site.js';

const guide = document.querySelector('#guide');
const labels = { web: 'the web', desktop: 'desktop', mobile: 'mobile', cli: 'the CLI' };
const links = guide.querySelectorAll('.switcher a, .systems a');

function showTarget() {
  const hash = location.hash.slice(1);
  const system = hash === 'ios' ? 'ios' : 'android';
  const target = hash === system ? 'mobile' : Object.hasOwn(labels, hash) ? hash : 'web';
  guide.dataset.target = target;
  document.querySelector('#platform').textContent = labels[target];
  document.querySelector('#folder').textContent = '.ubi-dist/' + target;
  document.title =
    (target === 'mobile'
      ? system === 'ios'
        ? 'iOS'
        : 'Android'
      : document.querySelector('.switcher a[href="#' + target + '"]').textContent) + ' · Ubi Platforms';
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
