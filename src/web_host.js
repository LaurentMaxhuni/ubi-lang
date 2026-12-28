import { mount } from './ui/renderer.mjs';
import * as app from './modules/{entry}';

const alert = document.querySelector('#error');
function report(error) {
  alert.textContent = String(error);
  alert.hidden = false;
}
document.addEventListener('keydown', event => {
  if (event.key === 'Escape') alert.hidden = true;
});
try {
  mount(document.querySelector('main'), app, { onError: report });
} catch (error) {
  report(error);
}
