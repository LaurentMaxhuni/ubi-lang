const size = 1000;
let inside = 0;
for (let row = 0; row < size; row++) {
  for (let column = 0; column < size; column++) {
    const a = (column * 3.0) / 1000.0 - 2.0;
    const b = (row * 2.0) / 1000.0 - 1.0;
    let x = 0.0;
    let y = 0.0;
    let steps = 0;
    while (steps < 200 && x * x + y * y <= 4.0) {
      const next = x * x - y * y + a;
      y = 2.0 * x * y + b;
      x = next;
      steps++;
    }
    if (steps === 200) inside++;
  }
}
console.log(inside);
