mod ubi;
use std::{hint::black_box, time::Instant};

fn sample(n: i32, f: &impl Fn(i32) -> i32) -> f64 {
    let start = Instant::now();
    for seed in 0..n {
        black_box(f(black_box(seed % 128)));
    }
    start.elapsed().as_secs_f64() * 1e9 / f64::from(n)
}

fn compare(name: &str, n: i32, rust: impl Fn(i32) -> i32, generated: impl Fn(i32) -> i32) {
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

fn main() {
    compare(
        "priority",
        8_000_000,
        |s| {
            let days = s - 64;
            let urgency = if days < 0 {
                3
            } else if days == 0 {
                2
            } else {
                1
            };
            urgency + if s % 2 == 0 { 3 } else { 0 }
        },
        |s| ubi::ubi_rank(s - 64, s % 2 == 0).unwrap(),
    );
    compare(
        "mix 4096",
        1000,
        |mut state| {
            for i in 0..4096 {
                state = (state * 31 + i) % 65521;
            }
            state
        },
        |s| ubi::ubi_mix(s).unwrap(),
    );
    let values: Vec<i32> = (0..4096).map(|i| (i * 37) % 101 - 50).collect();
    let input = |s| {
        let mut v = black_box(&values).clone();
        v[0] = s;
        v
    };
    let sum = |s| input(s).into_iter().filter(|x| *x > 0).sum();
    let checked = |s| {
        input(s)
            .into_iter()
            .filter(|x| *x > 0)
            .try_fold(0i32, i32::checked_add)
            .unwrap()
    };
    let pipeline = |s| ubi::ubi_positiveTotal(input(s)).unwrap();
    let direct = |s| ubi::ubi_positiveLoop(input(s)).unwrap();
    compare("filter + fold", 2000, sum, pipeline);
    compare("direct loop", 2000, sum, direct);
    compare("loop vs checked", 2000, checked, direct);
}
