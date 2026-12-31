fn round(seed: i32) -> i32 {
    let mut items: Vec<i32> = Vec::new();
    for n in 0..1000000 {
        items.push((n * 7 + seed) % 1000);
    }
    let mut kept: Vec<i32> = Vec::new();
    for n in items.iter() {
        if *n % 3 == 0 {
            kept.push(*n);
        }
    }
    let mut mapped: Vec<i32> = Vec::new();
    for n in kept.iter() {
        mapped.push(*n * 2 + 1);
    }
    let mut sum = 0;
    for n in mapped.iter() {
        sum = (sum + *n) % 1000003;
    }
    sum
}
fn main() {
    let mut total = 0;
    for seed in 0..20 {
        total = (total + round(seed)) % 1000003;
    }
    println!("{}", total);
}
