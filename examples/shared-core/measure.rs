use std::{hint::black_box, time::Instant};

fn sample<T>(n: i32, f: &impl Fn(i32) -> T) -> f64 {
    let start = Instant::now();
    for seed in 0..n {
        black_box(f(black_box(seed % 128)));
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(n)
}

pub fn compare<T: PartialEq + std::fmt::Debug>(
    name: &str,
    n: i32,
    rust: impl Fn(i32) -> T,
    generated: impl Fn(i32) -> T,
) {
    for seed in 0..128 {
        assert_eq!(rust(seed), generated(seed), "{name} seed {seed}");
    }
    sample(n, &rust);
    sample(n, &generated);
    let mut pairs = Vec::new();
    for i in 0..15 {
        let (r, u) = if i % 2 == 0 {
            (sample(n, &rust), sample(n, &generated))
        } else {
            let u = sample(n, &generated);
            (sample(n, &rust), u)
        };
        pairs.push((r, u, u / r));
    }
    let median = |get: fn(&(f64, f64, f64)) -> f64| {
        let mut times: Vec<_> = pairs.iter().map(get).collect();
        times.sort_by(f64::total_cmp);
        times[times.len() / 2]
    };
    println!(
        "{name:18} Rust {:9.2} ns   Ubi {:9.2} ns   {:5.2}x",
        median(|p| p.0),
        median(|p| p.1),
        median(|p| p.2)
    );
}
