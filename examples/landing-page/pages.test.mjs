import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';

const root = process.env.UBI_SITE_DIR;
const origin = 'https://ubi-lang.vercel.app';
const pages = [
  ['community', 'gallery hub', 'Ubi community — Contribute to Ubi', 'Meet Ubi contributors, find beginner issues, write your first package and join GitHub Discussions.'],
  ['components', 'gallery', 'Ubi UI — Component explorer', 'Explore live Ubi UI components, inspect their Ubi source and edit them in the browser playground.'],
  ['docs', 'docs', 'Ubi documentation — Learn the language and build an app', 'Learn Ubi with examples you can run and change on the page, then build a desktop app with saved data and tests.'],
  ['examples', 'gallery examples', 'Examples — Ubi', 'Run interactive Ubi apps, read their source and edit them in the playground.'],
  ['get-started', 'gallery platforms getting-started', 'Get started — Ubi', 'Install Ubi on Windows, macOS or Linux and build your first task app step by step.'],
  ['index', '', 'Ubi — A general-purpose programming language', 'Build websites, desktop apps, APIs and CLI tools with Ubi, a statically typed programming language. Preview your UI on Android and iOS.'],
  ['packages', 'gallery packages', 'Packages — Ubi', 'Search bundled Ubi libraries, copy install commands and run working examples in the playground.'],
  ['platforms', 'gallery platforms', 'Platforms — Ubi', 'Build and run Ubi apps on the web, desktop, Android, iOS and the command line.'],
  ['playground', 'play', 'Ubi Playground — Write and run Ubi', 'Edit, format and run Ubi programs in your browser with the Ubi WebAssembly interpreter.'],
  ['roadmap', 'gallery hub', 'Ubi roadmap — The path to 1.0', 'Follow Ubi from the 0.6 preview to 1.0, including language rules, the Cranelift experiment, packages and compatibility checks.'],
  ['showcase', 'gallery hub', 'Built with Ubi — Interactive project showcase', 'Try a packing list, Portuguese flashcards and a scorekeeper written in Ubi. Open the source and edit each app in your browser.'],
];
// docs.test.mjs checks that the sidebar lists exactly these guides.
for (const file of readdirSync(join(root, 'docs')).sort()) {
  const html = readFileSync(join(root, 'docs', file), 'utf8');
  const heading = html.match(/<h1>(.*?)<\/h1>/)[1];
  const about = html.match(/<meta name="description" content="([^"]*)">/)[1];
  pages.push(['docs/' + file.replace('.html', ''), 'docs guide', heading + ' — Ubi docs', about]);
}

test('the built website contains exactly the public pages', () => {
  const files = readdirSync(root, { recursive: true })
    .map(file => file.replaceAll('\\', '/')).filter(file => file.endsWith('.html'));
  assert.deepEqual(files.sort(), pages.map(([name]) => name + '.html').sort());
});

for (const [name, bodyClass, title, description] of pages) {
  test(name + ' preserves its metadata and main landmark', () => {
    const html = readFileSync(join(root, name + '.html'), 'utf8');
    const url = origin + (name === 'index' ? '/' : '/' + name + '.html');
    assert.deepEqual(html.match(/<title>.*?<\/title>/g), [`<title>${title}</title>`]);
    assert.deepEqual(html.match(/<link rel="canonical"[^>]*>/g), [`<link rel="canonical" href="${url}">`]);
    const tags = [...html.matchAll(/<meta (?:name|property)="(description|og:[^"]+|twitter:card)" content="([^"]*)">/g)];
    const expected = {
      description,
      'og:title': title,
      'og:description': description,
      'og:url': url,
      'og:type': 'website',
      'og:site_name': 'Ubi',
      'og:image': origin + '/share.png',
      'og:image:width': '1200',
      'og:image:height': '630',
      'og:image:alt': 'Build anything. In Ubi.',
      'twitter:card': 'summary_large_image',
    };
    assert.equal(tags.length, Object.keys(expected).length);
    assert.deepEqual(Object.fromEntries(tags.map(([, key, value]) => [key, value])), expected);
    assert.equal(html.match(/<body[^>]* class="([^"]*)"/)?.[1] ?? '', bodyClass);
    assert.equal(html.match(/<main\b/g)?.length, 1);
    const boot = html.indexOf('<script src="/theme-boot.js"></script>');
    assert.ok(boot > 0 && boot < html.search(/<link rel=["']stylesheet/));
  });
}

test('the short header leaves every main page in the footer and mobile menu', () => {
  const html = readFileSync(join(root, 'index.html'), 'utf8');
  const links = (part) => [...part.matchAll(/<a\b[^>]*>/g)].map(([tag]) => ({
    url: tag.match(/href="([^"]*)"/)[1],
    menuOnly: /menu-link|start-link/.test(tag),
  }));
  const menu = links(html.match(/<nav id="links"[\s\S]*?<\/nav>/)[0]);
  const header = menu.filter((link) => !link.menuOnly).map((link) => link.url);
  assert.deepEqual(header, ['/docs.html', '/playground.html', '/examples.html', '/packages.html']);
  const footer = links(html.match(/<footer[\s\S]*?<\/footer>/)[0]).map((link) => link.url);
  for (const { url } of menu) assert.ok(footer.includes(url), url + ' is missing from the footer');
  assert.ok(footer.includes('/roadmap.html'));
});
