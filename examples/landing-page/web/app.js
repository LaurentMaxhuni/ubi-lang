import { feedback } from './site.js';
const $ = (selector) => document.querySelector(selector);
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
      $('#platform-guide').href = '/platforms.html#' + button.textContent.toLowerCase();
      $('#platform-guide').textContent = button.textContent + ' guide →';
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
