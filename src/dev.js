let revision, assets, handle;
const overlay = document.createElement('pre');
overlay.setAttribute('role', 'alert');
overlay.style.cssText = 'position:fixed;inset:auto 16px 16px;max-height:40vh;z-index:9999;overflow:auto;background:#201b19;color:#fff;padding:20px;border:2px solid #ffb49a;white-space:pre-wrap;font:14px/1.5 monospace';
document.addEventListener('keydown', event => {
  if (event.key === 'Escape') overlay.remove();
});
function report(error) {
  overlay.textContent = String(error);
  if (!overlay.isConnected) document.body.append(overlay);
}

async function refresh(state) {
  if (state.errors.length) {
    report('Ubi compilation failed\n\n' + state.errors.join('\n\n'));
    return;
  }
  if (assets !== undefined && assets !== state.assets) return location.reload();
  assets = state.assets;
  if (!state.embedded && !window.ubiHotReload) {
    if (revision !== undefined) location.reload();
    return;
  }
  const path = state.entry.split('/').map(encodeURIComponent).join('/');
  const next = await import('/__ubi/live/' + state.revision + '/' + path);
  if (state.embedded) {
    if (!handle) {
      const { mount } = await import('/__ubi/ui/renderer.mjs');
      handle = mount(document.querySelector('main'), next, { onError: report });
    } else {
      handle.replaceApp(next);
    }
  } else {
    window.ubiHotReload(next);
  }
  overlay.remove();
}

async function poll() {
  try {
    const state = await fetch('/__ubi/status', {cache:'no-store'}).then(r => r.json());
    if (revision !== state.revision) {
      try { await refresh(state); }
      catch (error) { report('Ubi reload failed. Fix the source or refresh to reset state.\n\n' + error); }
      revision = state.revision;
    }
  } catch { /* Keep the current page when the dev server stops. */ }
  setTimeout(poll, 350);
}
poll();
