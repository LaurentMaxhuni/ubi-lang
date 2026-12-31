fn main() {
    let size = 1000;
    let mut inside = 0;
    for row in 0..size {
        for column in 0..size {
            let a = column as f64 * 3.0 / 1000.0 - 2.0;
            let b = row as f64 * 2.0 / 1000.0 - 1.0;
            let mut x = 0.0f64;
            let mut y = 0.0f64;
            let mut steps = 0;
            while steps < 200 && x * x + y * y <= 4.0 {
                let next = x * x - y * y + a;
                y = 2.0 * x * y + b;
                x = next;
                steps += 1;
            }
            if steps == 200 {
                inside += 1;
            }
        }
    }
    println!("{}", inside);
}
