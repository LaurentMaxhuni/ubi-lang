import { setNight, setPaused } from './landscape.js';

const $ = (selector) => document.querySelector(selector);
const menu = $('#menu');
const links = $('#links');
const mobile = matchMedia('(max-width: 700px)');
function toggleMenu(open) {
  menu.setAttribute('aria-expanded', String(open));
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
    !menu.contains(event.target) &&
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
function feedback(element, frames) {
  if (reduced.matches || document.body.dataset.paused === 'true') return;
  element.animate(frames, { duration: 260, easing: 'ease-out' });
}
function pause(value) {
  setPaused(value);
  document.body.dataset.paused = String(value);
  motion.textContent = value ? '▶' : 'Ⅱ';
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
  feedback(theme.querySelector('svg'), { transform: ['rotate(-60deg) scale(.65)', 'none'] });
}
applyTheme(scheduled);
theme.onclick = () => {
  const next = !document.documentElement.classList.contains('night');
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
  button.onclick = async () => {
    const code = button.closest('.source').querySelector('code');
    const status = $('[role=status]');
    clearTimeout(reset);
    button.disabled = true;
    button.textContent = 'Copying…';
    try {
      await navigator.clipboard.writeText(code.textContent);
      button.textContent = '✓ Copied';
      status.textContent = 'Copied to clipboard';
    } catch {
      getSelection().selectAllChildren(code);
      button.textContent = 'Selected';
      status.textContent = 'Text selected. Copy it manually.';
    } finally {
      button.disabled = false;
    }
    feedback(button, { scale: [0.92, 1.04, 1] });
    reset = setTimeout(() => (button.textContent = 'Copy'), 2000);
    clearTimeout(timer);
    timer = setTimeout(() => (status.textContent = ''), 3000);
  };
}

const heat = $('#heat');
const targets = document.querySelectorAll('.targets button');
try {
  const { altitude, targetNote } = await import('/__ubi/modules/src/main.mjs');
  function update() {
    const meters = altitude(heat.valueAsNumber);
    $('output').value = heat.value + '%';
    $('#result').textContent = 'altitude(' + heat.value + ') → ' + meters + ' m';
    $('.scene').style.setProperty('--height', meters / 1200);
    $('.balloon').style.transform = 'translateY(' + (660 - meters) / 14 + 'px)';
  }
  heat.oninput = update;
  heat.onchange = () => {
    feedback($('output'), { scale: [1, 1.16, 1] });
    feedback($('#result'), { backgroundColor: ['#74e7d630', '#ffffff0a'] });
  };
  update();
  heat.disabled = false;
  for (const button of targets) {
    button.onclick = () => {
      for (const item of targets) item.setAttribute('aria-pressed', String(item === button));
      $('#note').textContent = targetNote(button.textContent.toLowerCase());
      feedback($('#note'), { opacity: [0.4, 1], translate: ['0 6px', '0 0'] });
      feedback(button, { scale: [0.95, 1.03, 1] });
    };
  }
  targets[0].click();
} catch (error) {
  console.error(error);
  $('#result').textContent = $('#note').textContent =
    'Ubi module unavailable. Run ubi dev from the landing-page directory.';
  for (const button of targets) button.disabled = true;
}
