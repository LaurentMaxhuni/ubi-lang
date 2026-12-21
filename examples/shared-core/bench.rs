mod measure;
mod ubi;
use measure::compare;
use std::hint::black_box;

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
