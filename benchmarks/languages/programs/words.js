const words = [];
for (let n = 0; n < 200000; n++) words.push('w' + ((n * 7919) % 1009));
const text = words.join(' ');
const counts = new Map();
for (const word of text.split(' ')) counts.set(word, (counts.get(word) ?? 0) + 1);
console.log(counts.size * 1000 + (counts.get('w5') ?? 0));
