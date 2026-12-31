function round(seed) {
  const items = [];
  for (let n = 0; n < 1000000; n++) items.push((n * 7 + seed) % 1000);
  return items
    .filter((n) => n % 3 === 0)
    .map((n) => n * 2 + 1)
    .reduce((sum, n) => (sum + n) % 1000003, 0);
}
let total = 0;
for (let seed = 0; seed < 20; seed++) total = (total + round(seed)) % 1000003;
console.log(total);
