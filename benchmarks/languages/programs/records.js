function step(ball) {
  const x = ball.x + ball.vx;
  const y = ball.y + ball.vy;
  const hitX = x < 0 || x > 100;
  const hitY = y < 0 || y > 100;
  return {
    x,
    y,
    vx: hitX ? -ball.vx : ball.vx,
    vy: hitY ? -ball.vy : ball.vy,
    bounces: ball.bounces + (hitX || hitY ? 1 : 0),
  };
}
let balls = [];
for (let n = 0; n < 1000; n++) {
  balls.push({ x: n % 100, y: n % 37, vx: (n % 7) * 0.5 + 0.25, vy: (n % 5) * 0.5 + 0.25, bounces: 0 });
}
for (let i = 0; i < 5000; i++) balls = balls.map(step);
console.log(balls.reduce((sum, ball) => sum + ball.bounces, 0));
