const moonlight = {
  '#fffef4': '#374079',
  '#e4f5ff': '#293463',
  '#fffef2': '#b7caff',
  '#c9eaff': '#7489da',
  '#98ccf4': '#565fac',
  '#7bb5eb': '#424c96',
  '#6ba6e2': '#363e83',
  '#58bcdf': '#304b96',
  '#e2fbef': '#a4c6ff',
  '#94e6f8': '#5672bd',
  '#399bd4': '#254381',
  '#487fd0': '#262f69',
  '#5598dd': '#343d84',
  '#216daa': '#182858',
  '#3086b6': '#223876',
  '#12547b': '#111e46',
  '#127685': '#1b325e',
  '#093659': '#091433',
  '#07596a': '#122951',
  '#073451': '#070f29',
  '#095665': '#12224b',
  '#125946': '#081735',
  '#329553': '#173563',
  '#96ce44': '#476299',
  '#76ba3a': '#334a82',
  '#1c7645': '#102349',
  '#084338': '#060e24',
  '#3a853c': '#294075',
  '#ffb628': '#ffac64',
  '#ff845e': '#ee88aa',
  '#fff3b5': '#a59df6',
};
let night = false;
// Cache the detailed terrain. Only small sprites change between frames.
function draw(canvas) {
  const background = document.createElement('canvas');
  const ctx = background.getContext('2d');

  const h = (canvas.height = 320);
  const w = (canvas.width = Math.max(1, Math.round((h * canvas.clientWidth) / canvas.clientHeight)));
  background.width = w;
  background.height = h;
  const small = w < 340;
  let seed = 42;
  const rand = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const { floor, abs, sin, cos, max } = Math;
  function box(x, y, width, height, color) {
    ctx.fillStyle = night ? (moonlight[color] ?? color) : color;
    ctx.fillRect(floor(x), floor(y), floor(width), floor(height));
  }
  const sky = ctx.createLinearGradient(0, 0, 0, 260);
  sky.addColorStop(0, night ? '#070e2f' : '#91d2ff');
  sky.addColorStop(0.52, night ? '#202960' : '#d1efff');
  sky.addColorStop(1, night ? '#ae70ac' : '#fff9d8');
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
  if (night) {
    const cx = floor(w * (small ? 0.83 : 0.15)),
      cy = small ? 47 : 85;
    const radius = small ? 9 : 16;
    const glow = ctx.createRadialGradient(cx, cy, 0, cx, cy, radius * 3);
    glow.addColorStop(0, '#ffedb94d');
    glow.addColorStop(1, '#ffeaba00');
    box(cx - radius * 3, cy - radius * 3, radius * 6, radius * 6, glow);
    for (let y = -radius; y <= radius; y++) {
      for (let x = -radius; x <= radius; x++) {
        if (
          x * x + y * y <= radius ** 2 &&
          (x - radius * 0.46) ** 2 + (y + radius * 0.31) ** 2 > radius ** 2 * 0.79
        )
          box(cx + x, cy + y, 1, 1, '#ffedbc');
      }
    }
  } else {
    // A warm pixel sun matches the cached terrain and the crescent at night.
    const cx = floor(w * (small ? 0.83 : 0.80)), cy = small ? 53 : 77;
    const radius = small ? 9 : 15;
    const halo = ctx.createRadialGradient(cx, cy, radius * 0.4, cx, cy, radius * 2.8);
    halo.addColorStop(0, '#fff3b582');
    halo.addColorStop(1, '#ffe6a400');
    box(cx - radius * 3, cy - radius * 3, radius * 6, radius * 6, halo);
    for (let y = -radius; y <= radius; y++)
      for (let x = -radius; x <= radius; x++) {
        const distance = x * x + y * y;
        if (distance <= radius ** 2) {
          const highlight = x * 0.3 + y < radius * 0.2;
          box(cx + x, cy + y, 1, 1, distance > (radius - 1) ** 2 ? '#f2b964' : highlight ? '#fff2bb' : '#ffd77f');
        }
      }
  }
  cloud(-49, small ? 65 : 93, small ? 85 : 124);
  cloud(w - 49, small ? (night ? 72 : 46) : 68, 88);
  cloud(w * 0.16 - 26, 45, small ? 28 : 48);
  cloud(-60, 177, small ? 78 : 150);
  cloud(w - 98, 174, small ? 52 : 150);
  if (!small) cloud(w * 0.72, 193, 70);
  if (!small) cloud(w * 0.22, 203, 60);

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
  const front = canvas.getContext('2d');
  const stars = Array.from({ length: floor(w * 0.42) }, () => [
    floor(rand() * w),
    floor(rand() * 184),
    rand() * 6,
  ]);
  const flies = Array.from({ length: floor(w / 14) }, () => [rand() * w, rand() * 36 + 266, rand() * 6]);
  function pixel(x, y, color, width = 1, height = 1) {
    front.fillStyle = color;
    front.fillRect(floor(x), floor(y), width, height);
  }
  return (t) => {
    front.drawImage(background, 0, 0);
    if (night) {
      for (const [x, y, phase] of stars) {
        const light = 0.55 + 0.42 * sin(phase + t * 1.7);
        const behindText = y < 32 || (y > 54 && abs(x / w - 0.5) < (small ? 0.46 : 0.29));
        front.globalAlpha = behindText ? light * 0.16 : light;
        pixel(x, y, '#fff9df');
        if (!behindText && phase > 5.5 && light > 0.7) {
          front.globalAlpha = (light - 0.7) * 2;
          pixel(x - 1, y, '#ccdcff', 3);
          pixel(x, y - 1, '#ccdcff', 1, 3);
        }
      }
      const streak = (t + 9) % 14;
      if (streak < 1.4)
        for (let i = 0; i < 24; i++) {
          front.globalAlpha = sin((streak * Math.PI) / 1.4) * (1 - i / 24);
          pixel(w * 0.84 - streak * 68 + i, 12 + streak * 36 - i * 0.5, '#fff9db');
        }
    } else if (w >= 420) {
      for (const [x, y] of [
        [0.17, 124],
        [0.19, 119],
        [0.21, 129],
        [0.81, 74],
        [0.83, 70],
      ]) {
        const wing = sin(t * 4 + y);
        for (let i = -3; i <= 3; i++)
          pixel(x * w + i + sin(t * 0.28) * 13, y + sin(t + y) * 2 - abs(i) * wing * 0.7, '#396598');
      }
    }
    for (const [x, y, phase] of flies) {
      if (abs(x / w - 0.5) < 0.14) continue;
      const px = x + sin(t * 0.68 + phase) * 7,
        py = y + cos(t + phase) * 4;
      front.globalAlpha = 0.45 + 0.45 * sin(t * 2 + phase);
      pixel(px, py, night ? '#fff69b' : '#fff9cb');
      front.globalAlpha *= 0.24;
      pixel(px - 1, py - 1, night ? '#ffd955' : '#ffffff', 3, 3);
    }
    for (let i = 0; i < 18; i++) {
      front.globalAlpha = 0.42 + 0.4 * sin(i * 13 + t * 2);
      pixel(w * (0.49 + 0.032 * sin(i * 23)) + sin(t + i) * 3, base + 3 + i * 2, '#efffff', 2 + (i % 5));
    }
    front.globalAlpha = 1;
  };
}

const canvases = document.querySelectorAll('canvas');
const visible = new Set();
const frames = new Map();
let paused = true,
  timer,
  time = 0;
function animate() {
  clearInterval(timer);
  if (paused || !visible.size || document.hidden) return;
  timer = setInterval(() => {
    time += 0.08;
    for (const canvas of visible) frames.get(canvas)?.(time);
  }, 80);
}
function repaint(canvas) {
  if (!canvas.clientWidth || !canvas.clientHeight) return;
  const frame = draw(canvas);
  frames.set(canvas, frame);
  frame(time);
}
export function setNight(value) {
  night = value;
  canvases.forEach(repaint);
}
export function setPaused(value) {
  paused = value;
  animate();
}
const observer = new ResizeObserver((entries) => entries.forEach((entry) => repaint(entry.target)));
const visibility = new IntersectionObserver((entries) => {
  for (const entry of entries) {
    if (entry.isIntersecting) visible.add(entry.target);
    else visible.delete(entry.target);
  }
  animate();
});
document.addEventListener('visibilitychange', animate);
canvases.forEach((canvas) => {
  observer.observe(canvas);
  visibility.observe(canvas);
});
