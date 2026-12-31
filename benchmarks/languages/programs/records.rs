struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    bounces: i32,
}

fn step(ball: &Ball) -> Ball {
    let x = ball.x + ball.vx;
    let y = ball.y + ball.vy;
    let hit_x = x < 0.0 || x > 100.0;
    let hit_y = y < 0.0 || y > 100.0;
    Ball {
        x,
        y,
        vx: if hit_x { -ball.vx } else { ball.vx },
        vy: if hit_y { -ball.vy } else { ball.vy },
        bounces: ball.bounces + if hit_x || hit_y { 1 } else { 0 },
    }
}
fn main() {
    let mut balls: Vec<Ball> = Vec::new();
    for n in 0..1000 {
        balls.push(Ball {
            x: (n % 100) as f64,
            y: (n % 37) as f64,
            vx: (n % 7) as f64 * 0.5 + 0.25,
            vy: (n % 5) as f64 * 0.5 + 0.25,
            bounces: 0,
        });
    }
    for _ in 0..5000 {
        let mut next: Vec<Ball> = Vec::with_capacity(balls.len());
        for ball in balls.iter() {
            next.push(step(ball));
        }
        balls = next;
    }
    let mut total = 0;
    for ball in balls.iter() {
        total += ball.bounces;
    }
    println!("{}", total);
}
