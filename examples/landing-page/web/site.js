import { setIcon } from './ubi-ui/icons.mjs';
import { setNight, setPaused } from './landscape.js';

const $ = (selector) => document.querySelector(selector);
const menu = $('#menu');
const links = $('#links');
const mobile = matchMedia('(max-width: 700px)');
function toggleMenu(open) {
  menu.setAttribute('aria-expanded', String(open));
  if(!menu.querySelector('[data-ubi-icon-slot]'))menu.querySelector('[data-ubi-icon]')?.remove();
  setIcon(menu, open ? 'x' : 'menu');
  links.classList.toggle('open', open);
  links.inert = mobile.matches && !open;
  if (open || !mobile.matches) {
    const sections = [...links.querySelectorAll('a[href^="#"]')];
    const current =
      open &&
      sections.findLast((link) => $(link.hash).getBoundingClientRect().top <= innerHeight * 0.35);
    for (const link of sections) {
      if (link === current) link.setAttribute('aria-current', 'location');
      else link.removeAttribute('aria-current');
    }
  }
}
toggleMenu(false);
mobile.onchange = () => toggleMenu(false);
document.addEventListener('focusin', (event) => {
  if (links.classList.contains('open') && event.target !== menu && !links.contains(event.target))
    toggleMenu(false);
});
menu.onclick = (event) => {
  const open = menu.getAttribute('aria-expanded') !== 'true';
  toggleMenu(open);
  if (open && event.detail === 0) links.querySelector('a').focus({ preventScroll: true });
};
document.addEventListener('click', (event) => {
  if (
    links.classList.contains('open') &&
    !event.composedPath().includes(menu) &&
    (!links.contains(event.target) || event.target.closest('a'))
  )
    toggleMenu(false);
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && $('#links').classList.contains('open')) {
    toggleMenu(false);
    menu.focus();
  }
});

const motion = $('#motion');
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
export function feedback(element, frames) {
  if (reduced.matches || document.body.dataset.paused === 'true') return;
  element.animate(frames, { duration: 260, easing: 'ease-out' });
}
function pause(value) {
  setPaused(value);
  document.body.dataset.paused = String(value);
  if(!motion.querySelector('[data-ubi-icon-slot]'))motion.querySelector('[data-ubi-icon]')?.remove();
  setIcon(motion, value ? 'play' : 'pause');
  motion.setAttribute('aria-label', value ? 'Resume motion' : 'Pause motion');
}
pause(reduced.matches);
motion.onclick = () => {
  pause(document.body.dataset.paused !== 'true');
  feedback(motion, { rotate: ['-30deg', '0deg'] });
};
reduced.onchange = (event) => pause(event.matches);

const theme = $('#theme');
function nightNow() {
  const hour = new Date().getHours();
  return hour >= 19 || hour < 7;
}
let scheduled = nightNow();
function applyTheme(night) {
  document.documentElement.classList.toggle('night', night);
  theme.setAttribute('aria-pressed', String(night));
  theme.title = night ? 'Switch to day' : 'Switch to night';
  setNight(night);
  if(!theme.querySelector('[data-ubi-icon-slot]'))theme.querySelector('[data-ubi-icon]')?.remove();
  setIcon(theme, night ? 'sun' : 'moon');
  feedback(theme.querySelector('svg'), { transform: ['rotate(-60deg) scale(.65)', 'none'] });
}
// Keep a manual theme across pages until the next 7 AM or 7 PM.
function timeSlot() {
  const now = new Date();
  now.setHours(now.getHours() - 7);
  return now.toDateString() + (now.getHours() < 12 ? ' day' : ' night');
}
let initial = scheduled;
try {
  if (sessionStorage.getItem('ubi-theme-slot') === timeSlot()) {
    initial = sessionStorage.getItem('ubi-theme') === 'night';
  }
} catch {
  /* Storage may be disabled. */
}
applyTheme(initial);
theme.onclick = () => {
  const next = !document.documentElement.classList.contains('night');
  try {
    sessionStorage.setItem('ubi-theme', next ? 'night' : 'day');
    sessionStorage.setItem('ubi-theme-slot', timeSlot());
  } catch {
    /* The toggle still works for this page. */
  }
  if (document.startViewTransition && !reduced.matches && document.body.dataset.paused !== 'true') {
    document.startViewTransition(() => applyTheme(next));
  } else applyTheme(next);
};
// A manual choice lasts until the next local sunrise or evening boundary.
function checkTime() {
  const next = nightNow();
  if (scheduled !== next) applyTheme(next);
  scheduled = next;
}
setInterval(checkTime, 60000);
document.addEventListener('visibilitychange', checkTime);

let timer;
for (const button of document.querySelectorAll('.copy')) {
  let reset;
  const label=(text, icon)=>{button.textContent=text;setIcon(button,icon,'start');};
  label('Copy','copy');
  button.onclick = async () => {
    const code = button.closest('.source').querySelector('code');
    const status = $('body > [role=status]');
    clearTimeout(reset);
    button.disabled = true;
    button.textContent = 'Copying…';
    try {
      await navigator.clipboard.writeText(code.textContent);
      label('Copied', 'check');
      status.textContent = 'Copied to clipboard';
    } catch {
      getSelection().selectAllChildren(code);
      label('Selected', 'copy');
      status.textContent = 'Text selected. Copy it manually.';
    } finally {
      button.disabled = false;
    }
    feedback(button, { scale: [0.92, 1.04, 1] });
    reset = setTimeout(() => label('Copy','copy'), 2000);
    clearTimeout(timer);
    timer = setTimeout(() => (status.textContent = ''), 3000);
  };
}
