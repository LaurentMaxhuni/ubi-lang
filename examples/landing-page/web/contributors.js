// The page ships with a list of contributors. This adds anyone whose pull
// request was merged since the last deploy.
const repository = 'LaurentMaxhuni/ubi-lang';
const owner = 'LaurentMaxhuni';
const search = 'https://api.github.com/search/issues?per_page=100&q=' +
  encodeURIComponent(`repo:${repository} is:pr is:merged -author:${owner}`);

export async function fetchMerged(get = fetch) {
  const pulls = [];
  // GitHub search returns at most 1,000 results, or ten pages.
  for (let page = 1; page <= 10; page++) {
    const response = await get(search + '&page=' + page);
    if (!response.ok) throw new Error('GitHub returned ' + response.status);
    const data = await response.json();
    if (data.incomplete_results) throw new Error('GitHub returned a partial list');
    pulls.push(...data.items);
    if (!data.items.length || pulls.length >= data.total_count) break;
  }
  return pulls;
}

export function mergePeople(known, pulls) {
  const merged = new Map();
  for (const { user } of pulls) {
    if (!user || user.type === 'Bot' || user.login === owner) continue;
    const id = String(user.id);
    merged.set(id, { id, login: user.login, count: (merged.get(id)?.count ?? 0) + 1 });
  }
  // Keep people from the shipped list even if GitHub omits them.
  for (const person of known) {
    const current = merged.get(person.id);
    merged.set(person.id, current ? { ...current, count: Math.max(current.count, person.count) } : person);
  }
  return [...merged.values()].sort((a, b) =>
    b.count - a.count || a.login.toLowerCase().localeCompare(b.login.toLowerCase(), 'en'));
}

export const countLabel = (count) => count + (count === 1 ? ' merged PR' : ' merged PRs');

function update(card, { id, login, count }) {
  card.dataset.id = id;
  card.dataset.count = count;
  card.href = `https://github.com/${repository}/pulls?q=` +
    encodeURIComponent(`is:pr is:merged author:${login}`);
  const image = card.querySelector('img');
  const source = `https://avatars.githubusercontent.com/u/${id}?s=120`;
  if (image.src !== source) image.src = source;
  card.querySelector('strong').textContent = login;
  card.querySelector('small').textContent = countLabel(count);
  return card;
}

export async function showContributors(list) {
  const cards = new Map([...list.children].map((card) => [card.dataset.id, card]));
  const known = [...cards.values()].map((card) => ({
    id: card.dataset.id,
    login: card.querySelector('strong').textContent,
    count: Number(card.dataset.count),
  }));
  let people;
  try {
    people = mergePeople(known, await fetchMerged());
  } catch {
    return; // The shipped list stays in place.
  }
  if (JSON.stringify(people) === JSON.stringify(known)) return;
  const template = list.firstElementChild;
  // Moving a focused link would drop keyboard focus, so restore it afterwards.
  const focused = list.contains(document.activeElement) ? document.activeElement : null;
  list.append(...people.map((person) =>
    update(cards.get(person.id) ?? template.cloneNode(true), person)));
  focused?.focus({ preventScroll: true });
}
