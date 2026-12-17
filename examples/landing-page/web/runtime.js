import { mount } from './ubi-ui/renderer.mjs';

// One worker and one serial event queue per preview. Superseded programs
// cannot send updates to a newly selected component.
export function createRuntime(root, receive, stop, preview = false, previewTheme) {
  let worker, timeout, handle, model, view;
  let pending = false;
  const queue = [];
  const theme = () => previewTheme?.() ?? (document.documentElement.classList.contains('night') ? 'dark' : 'light');
  const motion = () => (document.body.dataset.paused === 'true' ? 'reduced' : 'system');
  new MutationObserver(() => handle?.setTheme(theme())).observe(document.documentElement, {
    attributeFilter: ['class'],
  });
  new MutationObserver(() => handle?.setMotion(motion())).observe(document.body, {
    attributeFilter: ['data-paused'],
  });

  function cancel() {
    clearTimeout(timeout);
    if (pending) {
      worker?.terminate();
      worker = null;
    }
    pending = false;
    queue.length = 0;
    handle?.dispose();
    handle = null;
    root.replaceChildren();
  }
  function send(request) {
    pending = true;
    timeout = setTimeout(() => stop('Stopped after 8 seconds. Try a smaller program.'), 8000);
    try {
      worker ??= new Worker('/runner.js');
      worker.onerror = () => stop('The browser worker could not run. Retry or reload this page.');
      worker.onmessage = ({ data }) => {
        clearTimeout(timeout);
        pending = false;
        receive(data, !!request.event);
      };
      worker.postMessage(request);
    } catch {
      stop('This browser could not start a worker.');
    }
  }
  function sendEvent() {
    if (queue.length && !pending && handle) send({ model, event: queue.shift() });
  }
  function present(data) {
    view = data.view;
    model = data.model;
    if (handle) handle.setModel(model);
    else
      handle = mount(
        root,
        { init: () => model, view: () => view, update: () => model },
        {
          theme: theme(),
          motion: motion(),
          preview,
          onEvent(event) {
            if (queue.length >= 64) return stop('Too many pending events. Run again.');
            queue.push(event);
            sendEvent();
          },
          onError(error) {
            stop(error.message);
          },
        },
      );
    sendEvent();
  }
  return { cancel, send, present, refreshTheme: () => handle?.setTheme(theme()) };
}
