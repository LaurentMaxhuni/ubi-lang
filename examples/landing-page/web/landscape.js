// Paint once per size at a fixed pixel-art resolution.
function draw(canvas) {
  const ctx = canvas.getContext('2d');

  const h = (canvas.height = 320);
  const w = (canvas.width = Math.round((h * canvas.clientWidth) / canvas.clientHeight));
  const small = w < 340;
  let seed = 42;
  const rand = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const { floor, abs, sin, cos, max } = Math;
  function box(x, y, width, height, color) {
    ctx.fillStyle = color;
    ctx.fillRect(floor(x), floor(y), floor(width), floor(height));
  }
  const sky = ctx.createLinearGradient(0, 0, 0, 260);
  sky.addColorStop(0, '#91d2ff');
  sky.addColorStop(0.52, '#d1efff');
  sky.addColorStop(1, '#fff9d8');
  box(0, 0, w, h, sky);

  function cloud(x, y, size) {
    for (let i = 0; i < size; i++) {
      const t = i / size;
      const tall = max(
        0,
        ...[
          [0.19, 0.078],
          [0.36, 0.12],
          [0.49, 0.19],
          [0.64, 0.13],
          [0.78, 0.073],
          [0.89, 0.04],
        ].map(([center, r]) => Math.sqrt(max(0, r * r - (center - t) ** 2))),
      );
      const top = y - floor((tall * size + rand()) / 2) * 2;
      box(x + i, top, 1, y - top, '#fffef4');
      const shadow = floor((tall * size * 0.45 + 2 * sin(i / 6) + rand()) / 2) * 2;
      if (shadow > 0) box(x + i, y - shadow, 1, shadow, '#e4f5ff');
    }
    for (let i = 0; i < 6; i++) box(x + rand() * size, y + rand() * 5, 3 + rand() * 14, 1, '#fffef4');
  }
  cloud(-49, small ? 65 : 93, small ? 85 : 124);
  cloud(w - 49, small ? 46 : 68, 88);
  cloud(w * 0.16 - 26, 45, small ? 28 : 48);
  cloud(-60, 177, small ? 78 : 150);
  cloud(w - 98, 174, small ? 52 : 150);
  if (!small) cloud(w * 0.72, 193, 70);
  if (!small) cloud(w * 0.22, 203, 60);
  // Distant birds
  for (const [x, y] of [
    [0.19, 124],
    [0.21, 119],
    [0.23, 129],
    [0.81, 74],
    [0.83, 70],
  ]) {
    if (w < 420) break;
    for (let i = -3; i <= 3; i++) box(x * w + i, y - Math.min(2, abs(i)), 1, 1, '#396598');
  }

  // Broken ridgelines with sunlit snow and a shaded eastern face.
  const base = small ? 261 : 249;
  for (let x = 0; x < w; x++) {
    const t = x / w;
    const ridge = max(
      ...[
        [0, 58],
        [0.107, 74],
        [0.19, 59],
        [0.31, 35],
        [0.48, 16],
        [0.62, 29],
        [0.79, 55],
        [0.89, 78],
        [1, 65],
      ].map(([p, a]) => a - abs(p - t) * Math.min(w * 0.92, 490)),
    );
    const peak = base - ridge * (small ? 0.58 : 1) + sin(x * 0.16) * 3 + cos(x * 0.45) + rand() * 2;
    for (let y = floor(peak); y < base; y++) {
      const z = y - peak;
      const shade =
        sin(x * 0.175 - z * 0.09) +
        cos(x * 0.057 - z * 0.13) +
        sin(x * 0.41 + z * 0.21) * 0.45 +
        rand() * 0.35;
      const snow = z < ridge * 0.26 + shade * 4 + sin(x * 0.75) * 2 - 5;
      box(
        x,
        y,
        1,
        1,
        snow
          ? shade < 0
            ? '#fffef2'
            : '#c9eaff'
          : shade < -0.3
            ? '#98ccf4'
            : shade < 0.65
              ? '#7bb5eb'
              : '#6ba6e2',
      );
    }
  }
  box(0, base, w, h - base, '#58bcdf');
  for (let i = 0; i < w * 1.7; i++) {
    const x = rand() * w,
      y = rand() * 65;
    box(
      x,
      base + y,
      rand() * 13 + 1,
      1,
      abs(x / w - 0.48) < rand() * 0.17 ? '#e2fbef' : y < 22 ? '#94e6f8' : '#399bd4',
    );
  }
  function pine(x, y, size, dark, light) {
    box(x - 1, y - size, 2, size, dark);
    for (let j = 0; j < size * 0.92; j++) {
      const width = floor(
        (j * 0.15 + 1) * (1 - ((j % max(3, floor(size / 7))) / size) * 3) + rand() * 1.8,
      );
      const row = y - size + j;
      box(x - width, row, width * 2 + 1, 1, dark);
      box(x - width, row, rand() * width + 1, 1, light);
    }
  }
  const layers = [
    ['#487fd0', '#5598dd'],
    ['#216daa', '#3086b6'],
    ['#12547b', '#127685'],
    ['#093659', '#07596a'],
  ];
  layers.forEach(([dark, light], i) => {
    for (let x = 0; x < w; x++) {
      const t = abs(x / w - 0.5) * 2;
      const y =
        base + 10 + i * 15 - t * (51 + i * 4) + sin(x * 0.047 + i * 3) * 4 + sin(x * 0.018 + i) * 5;
      if (y > base + i * 16 + 2) continue;
      box(x, y, 1, base + i * 16 + 4 - y, dark);
      if (rand() < 0.5) pine(x, y + 1, 3 + rand() * (4 + i * 5), dark, light);
    }
  });
  for (const side of [0, 1]) {
    for (let i = 0; i < 18; i++) {
      const t = rand() * 0.25;
      pine((side ? 1 - t : t) * w, 306, 25 + (1 - t * 4) * rand() * 78, '#073451', '#095665');
    }
  }
  // Grassy banks, sunlit tufts and wildflowers.
  for (let x = 0; x < w; x++) {
    const y = 310 - 31 * ((2 * x) / w - 1) ** 2 + sin(x * 0.046) * 3 + rand() * 2;
    box(x, y, 1, h - y + 1, '#125946');
    box(x, y, 1, 5 + rand() * 9, '#329553');
    box(x, y, 1, 2 + rand() * 4, '#96ce44');
    if (rand() < 0.55) box(x, y - rand() * 4, 1, 5, '#76ba3a');
    for (let j = y + 5; j < h; j += 3) {
      if (rand() < 0.48) box(x, j, 2, 2, rand() < 0.5 ? '#1c7645' : '#084338');
    }
    if (rand() < 0.13) {
      const top = y + rand() * 13 - 6;
      box(x, top, 1, 6, '#3a853c');
      box(x - 1, top, 3, 2, ['#ffb628', '#fff3b5', '#ff845e'][floor(rand() * 3)]);
      box(x, top - 1, 1, 2, '#fffbc1');
    }
  }
}
const observer = new ResizeObserver((entries) => entries.forEach((entry) => draw(entry.target)));
document.querySelectorAll('canvas').forEach((canvas) => observer.observe(canvas));
