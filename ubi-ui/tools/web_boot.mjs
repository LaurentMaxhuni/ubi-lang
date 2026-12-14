import { mount } from './renderer.mjs';

const root = document.getElementById('app');
const error = document.getElementById('error');
const slug = root.dataset.slug;
const params = new URLSearchParams(location.search);
if (params.get('showcase') === 'true') root.dataset.showcase = '';
const validTheme = value => ['light', 'dark', 'system'].includes(value);
let theme = validTheme(params.get('theme')) ? params.get('theme') : 'system';
let handle;
function report(fault) {
  const message = fault instanceof Error ? fault.message : String(fault);
  error.textContent = `Unable to render this Ubi example: ${message}`;
  error.hidden = false;
  document.documentElement.dataset.ubiStatus = 'error';
  if (parent !== window) parent.postMessage({ type: 'ubi-preview-status', status: 'error', message }, location.origin);
}
try {
  if (!/^[a-z0-9-]+$/.test(slug)) throw new TypeError('Invalid example slug');
  const app = await import(new URL(`../${slug}/app.mjs`, import.meta.url));
  const motion=['system','full','reduced'].includes(params.get('motion'))?params.get('motion'):'system';
  // The gallery's own switch controls its theme through the Ubi reducer.
  const gallery = slug === 'gallery';
  handle = mount(root, app, { theme: gallery ? undefined : theme, motion, preview: params.get('preview') === 'true', onError: report });
  function syncTheme(mode) {
    if (!gallery) return handle.setTheme(mode);
    const dark = mode === 'system' ? matchMedia('(prefers-color-scheme: dark)').matches : mode === 'dark';
    const toggle = root.querySelector('[data-ubi-key="theme"] input');
    if (toggle && toggle.checked !== dark) toggle.click();
  }
  if (gallery) syncTheme(theme);
  document.documentElement.dataset.ubiStatus = 'ready';
  if (parent !== window) parent.postMessage({ type: 'ubi-preview-status', status: 'ready' }, location.origin);
  // The documentation owns this frame. Other windows cannot change its state.
  addEventListener('message', event => {
    if (event.source !== parent || event.origin !== location.origin || !event.data) return;
    if(event.data.type==='ubi-preview-theme' && validTheme(event.data.theme) && theme !== event.data.theme) {
      theme = event.data.theme;
      syncTheme(theme);
    }
    if(event.data.type==='ubi-preview-motion'&&['system','full','reduced'].includes(event.data.motion))handle.setMotion(event.data.motion);
  });
  addEventListener('pagehide', () => handle.dispose(), { once: true });
} catch (fault) { report(fault); }
