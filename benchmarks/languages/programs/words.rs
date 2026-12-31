use std::collections::HashMap;

fn text() -> String {
    let mut words: Vec<String> = Vec::new();
    for n in 0..200000 {
        words.push(format!("w{}", n * 7919 % 1009));
    }
    words.join(" ")
}
fn main() {
    let text = text();
    let mut counts: HashMap<String, i32> = HashMap::new();
    for word in text.split(' ') {
        *counts.entry(word.to_string()).or_insert(0) += 1;
    }
    let common = *counts.get("w5").unwrap_or(&0);
    println!("{}", counts.len() as i32 * 1000 + common);
}
