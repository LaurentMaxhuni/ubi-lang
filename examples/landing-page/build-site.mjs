// Produce a fresh static site without requiring a running Ubi dev server.
import { execFileSync } from 'node:child_process';
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const project = fileURLToPath(new URL('.', import.meta.url));
const root = fileURLToPath(new URL('../../', import.meta.url));
const target = join(root, 'target');
mkdirSync(target, { recursive: true });
const output = mkdtempSync(join(target, 'ubi-site-'));
const modules = join(output, '__ubi', 'modules');
execFileSync(
  'cargo',
  [
    'run',
    '--locked',
    '--bin',
    'ubi',
    '--',
    'build',
    '--root',
    project,
    '--target',
    'web',
    '--out-dir',
    modules,
  ],
  { cwd: root, stdio: 'inherit' },
);
cpSync(join(project, 'web'), output, { recursive: true });

// Serialize the same trusted views that host.js mounts for interactive use.
const { view } = await import(pathToFileURL(join(modules, 'src/main.mjs')));
const escape = (s) =>
  s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
const voidTags = new Set(['br', 'hr', 'img', 'input', 'source', 'wbr']);
function html({ tag, attributes, children, content }) {
  if (!tag) return escape(content);
  const attrs = attributes.map(({ name, value }) => ` ${name}="${escape(value)}"`).join('');
  const start = `<${tag}${attrs}>`;
  return voidTags.has(tag) ? start : start + children.map(html).join('') + `</${tag}>`;
}

const origin = 'https://ubi-lang.vercel.app';
// Serve the repository's installer so the site always offers the latest release.
copyFileSync(join(root, 'scripts', 'install.ps1'), join(output, 'install.ps1'));
const urls = [];
for (const file of readdirSync(output).filter((name) => name.endsWith('.html'))) {
  const path = join(output, file);
  const shell = readFileSync(path, 'utf8');
  const page = file.slice(0, -5);
  const url = origin + (page === 'index' ? '/' : '/' + file);
  if (!shell.includes(`data-page="${page}"`) || !shell.includes(`property="og:url" content="${url}"`)) {
    throw new Error(`Check route metadata in ${file}`);
  }
  const body = view(page).map(html).join('');
  if (!body.includes('<main') || !shell.includes('<noscript>')) throw new Error(`Missing content in ${file}`);
  writeFileSync(path, shell
    .replace('</head>', `  <link rel="canonical" href="${url}">\n</head>`)
    .replace(/<noscript>.*?<\/noscript>/, () => body + '<noscript>Enable JavaScript for interactive controls.</noscript>'));
  urls.push(`  <url><loc>${url}</loc></url>`);
}
writeFileSync(join(output, 'sitemap.xml'), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${urls.join('\n')}
</urlset>
`);
writeFileSync(join(output, 'robots.txt'), `User-agent: *\nAllow: /\nSitemap: ${origin}/sitemap.xml\n`);

// Keep downloadable guides in sync with this build, including repo links.
const [, version] = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^version = "(.+)"/m);
for (const name of ['AI', 'TOUR', 'REFERENCE']) {
  const source = readFileSync(join(root, 'docs', name + '.md'), 'utf8');
  const base = `https://github.com/LaurentMaxhuni/ubi-lang/blob/v${version}/docs/`;
  writeFileSync(join(output, name + '.md'), source.replace(/\]\((?!https?:|#)([^)]+)\)/g,
    (_, link) => '](' + new URL(link, /^(AI|TOUR|REFERENCE)\.md(#|$)/.test(link) ? origin : base).href + ')'));
}
copyFileSync(join(project, 'Geist-LICENSE.txt'), join(output, 'Geist-LICENSE.txt'));
const wasm = new WebAssembly.Module(readFileSync(join(output, 'playground.wasm')));
if (!WebAssembly.Module.exports(wasm).some((entry) => entry.name === 'run_project')) {
  throw new Error('Rebuild the playground with build-playground.mjs');
}
console.log(output);
