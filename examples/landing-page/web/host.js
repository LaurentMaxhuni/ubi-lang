import { createIcon } from './ubi-ui/icons.mjs';

// Render the compiled site's trusted Ubi view before connecting browser effects.
function render({ tag, attributes, children, content }, svg = false) {
  if (!tag) return document.createTextNode(content);
  const icon = tag === 'span' && attributes.find(({ name }) => name === 'data-site-icon');
  if (icon) return createIcon(document, icon.value) ?? document.createElement('span');
  const vector = svg || tag === 'svg';
  const node = vector
    ? document.createElementNS('http://www.w3.org/2000/svg', tag)
    : document.createElement(tag);
  for (const { name, value } of attributes) node.setAttribute(name, value);
  for (const child of children) node.append(render(child, vector));
  return node;
}

const { page, host } = document.body.dataset;
try {
  const { view } = await import('/__ubi/modules/src/main.mjs');
  document.body.inert = true;
  document.body.replaceChildren(...view(page).map((node) => render(node)));
  await import(host);
  if (location.hash)
    document.getElementById(location.hash.slice(1))?.scrollIntoView({ behavior: 'instant' });
} catch (error) {
  console.error(error);
  const message = document.createElement('p');
  message.setAttribute('role', 'alert');
  message.textContent =
    'Ubi could not load this page. Check your connection and reload.';
  document.body.prepend(message);
} finally {
  document.body.inert = false;
}
