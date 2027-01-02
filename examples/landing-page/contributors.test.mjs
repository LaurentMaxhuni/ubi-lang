import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import test from 'node:test';
import { countLabel, fetchMerged, mergePeople } from './web/contributors.js';

const pull = (id, login, type = 'User') => ({ user: { id, login, type } });
const reply = (data, status = 200) => ({ ok: status === 200, status, json: async () => data });

test('counts pull requests per person and puts the most first', () => {
  const people = mergePeople([], [pull(1, 'zed'), pull(2, 'Bea'), pull(3, 'ann'), pull(1, 'zed')]);
  assert.deepEqual(people, [
    { id: '1', login: 'zed', count: 2 },
    { id: '3', login: 'ann', count: 1 },
    { id: '2', login: 'Bea', count: 1 },
  ]);
});

test('leaves out bots, deleted accounts and the maintainer', () => {
  assert.deepEqual(mergePeople([], [
    pull(1, 'dependabot[bot]', 'Bot'), { user: null }, pull(152623037, 'LaurentMaxhuni'),
  ]), []);
});

test('keeps shipped people, the higher count and a changed username', () => {
  const known = [{ id: '1', login: 'old', count: 3 }, { id: '2', login: 'gone', count: 1 }];
  assert.deepEqual(mergePeople(known, [pull(1, 'new')]), [
    { id: '1', login: 'new', count: 3 }, { id: '2', login: 'gone', count: 1 },
  ]);
});

test('reads every page', async () => {
  const urls = [];
  const items = Array.from({ length: 101 }, (_, id) => pull(id, 'person' + id));
  const pulls = await fetchMerged(async (url) => {
    urls.push(url);
    const page = Number(new URL(url).searchParams.get('page'));
    return reply({ total_count: 101, items: items.slice((page - 1) * 100, page * 100) });
  });
  assert.equal(pulls.length, 101);
  assert.equal(urls.length, 2);
});

test('rejects rate limits and partial results so the shipped list stays', async () => {
  await assert.rejects(fetchMerged(async () => reply({}, 403)));
  await assert.rejects(fetchMerged(async () => reply({ total_count: 1, incomplete_results: true, items: [] })));
});

test('writes one merged PR in the singular', () => {
  assert.equal(countLabel(1), '1 merged PR');
  assert.equal(countLabel(2), '2 merged PRs');
});

test('the built page lists every contributor in the same order as the live list', () => {
  const html = readFileSync(join(process.env.UBI_SITE_DIR, 'community.html'), 'utf8');
  const cards = [...html.matchAll(/<a\b[^>]*data-id="(\d+)"[^>]*>.*?<strong>(.*?)<\/strong><small>(.*?)<\/small>/gs)];
  const known = cards.map(([, id, login, label]) => ({ id, login, count: parseInt(label) }));
  assert.ok(known.length >= 7);
  assert.equal(new Set(known.map(({ id }) => id)).size, known.length);
  assert.deepEqual(mergePeople(known, []), known);
  assert.deepEqual(cards.map(([, , , label]) => label), known.map(({ count }) => countLabel(count)));
  assert.match(html, /Creator &amp; maintainer/);
});
