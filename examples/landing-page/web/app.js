import { setNight, setPaused } from './landscape.js';

const $ = (selector) => document.querySelector(selector);
const menu = $('#menu');
function toggleMenu(open) {
  menu.setAttribute('aria-expanded', String(open));
  $('#links').classList.toggle('open', open);
}
menu.onclick = () => {
  const open = menu.getAttribute('aria-expanded') !== 'true';
  toggleMenu(open);
  if (open) document.querySelector('#links a').focus();
};
document.addEventListener('click', (event) => {
  if (!menu.contains(event.target)) toggleMenu(false);
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && $('#links').classList.contains('open')) {
    toggleMenu(false);
    menu.focus();
  }
});

const motion = $('#motion');
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
function pause(value) {
  setPaused(value);
  document.body.dataset.paused = String(value);
  motion.textContent = value ? '▶' : 'Ⅱ';
  motion.setAttribute('aria-label', value ? 'Resume motion' : 'Pause motion');
}
pause(reduced.matches);
motion.onclick = () => pause(document.body.dataset.paused !== 'true');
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
}
applyTheme(scheduled);
theme.onclick = () => {
  const next = !document.documentElement.classList.contains('night');
  if (document.startViewTransition && document.body.dataset.paused !== 'true') {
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
  button.onclick = async () => {
    const code = button.closest('.source').querySelector('code');
    const status = $('[role=status]');
    try {
      await navigator.clipboard.writeText(code.textContent);
      status.textContent = 'Copied to clipboard';
    } catch {
      getSelection().selectAllChildren(code);
      status.textContent = 'Text selected. Copy it manually.';
    }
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
  update();
  heat.disabled = false;
  for (const button of targets) {
    button.onclick = () => {
      for (const item of targets) item.setAttribute('aria-pressed', String(item === button));
      $('#note').textContent = targetNote(button.textContent.toLowerCase());
    };
  }
  targets[0].click();
} catch (error) {
  console.error(error);
  $('#result').textContent = $('#note').textContent =
    'Ubi module unavailable. Run ubi dev from the landing-page directory.';
  for (const button of targets) button.disabled = true;
}
