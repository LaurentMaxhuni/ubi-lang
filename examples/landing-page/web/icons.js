import { createIcon } from './ubi-ui/icons.mjs';

for (const slot of document.querySelectorAll('[data-site-icon]')) {
  const icon = createIcon(document, slot.dataset.siteIcon);
  if (icon) slot.replaceWith(icon);
}
