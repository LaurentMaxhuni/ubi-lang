#[cfg(not(allocations))]
mod measure;
mod ubi;
#[cfg(not(allocations))]
use measure::compare;
use std::{collections::HashMap, hint::black_box};

#[cfg(allocations)]
mod memory {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    static BYTES: AtomicUsize = AtomicUsize::new(0);
    struct Counting;
    #[global_allocator]
    static HEAP: Counting = Counting;
    // SAFETY: every request is passed unchanged to the same system allocator.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size(), Relaxed);
            System.alloc(layout)
        }
        unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
            System.dealloc(p, layout)
        }
        unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(size, Relaxed);
            System.realloc(p, layout, size)
        }
    }
    fn count<T>(f: impl Fn(i32) -> T) -> (usize, usize) {
        CALLS.store(0, Relaxed);
        BYTES.store(0, Relaxed);
        for s in 0..128 {
            std::hint::black_box(f(std::hint::black_box(s)));
        }
        (CALLS.load(Relaxed), BYTES.load(Relaxed))
    }
    pub fn compare<T: PartialEq + std::fmt::Debug>(
        name: &str,
        _: i32,
        r: impl Fn(i32) -> T,
        u: impl Fn(i32) -> T,
    ) {
        for s in 0..128 {
            assert_eq!(r(s), u(s));
        }
        let (rc, rb) = count(r);
        let (uc, ub) = count(u);
        println!("{name:18} calls {rc}/{uc} bytes {rb}/{ub} (Rust/Ubi)");
    }
}
#[cfg(allocations)]
use memory::compare;

fn main() {
    let entries: Vec<_> = (0..1024).map(|i| (i, i * 7)).collect();
    let pairs = || black_box(&entries).clone();
    let key = |s| s * 11;
    compare(
        "ordered lookup",
        10000,
        |s| pairs().iter().find(|e| e.0 == key(s)).map(|e| e.1),
        |s| ubi::ubi_lookup(pairs().into(), key(s)).unwrap(),
    );
    compare(
        "ordered update",
        10000,
        |s| {
            let mut m = pairs();
            if let Some(e) = m.iter_mut().find(|e| e.0 == key(s)) {
                e.1 = s
            } else {
                m.push((key(s), s))
            }
            m
        },
        |s| ubi::ubi_update(pairs().into(), key(s), s).unwrap().into_entries(),
    );
    let keys: Vec<i32> = (0..1024).map(|i| i * 37 % 991).collect();
    let input = || black_box(&keys).clone();
    compare(
        "hash index",
        100,
        |s| {
            let xs = input();
            let mut index = HashMap::with_capacity(xs.len());
            for x in xs {
                index.insert(x, x);
            }
            index.get(&key(s)).copied()
        },
        |s| ubi::ubi_indexKeys(input(), key(s)).unwrap(),
    );
    let text = "Café, λ, Ubi 🦀 / mobile / Rust ".repeat(256);
    let string = |s: i32| black_box(&text)[(s % 3) as usize..].to_owned();
    compare(
        "ASCII uppercase",
        12000,
        |s| {
            let mut x = string(s);
            x.make_ascii_uppercase();
            x
        },
        |s| ubi::ubi_uppercase(string(s)).unwrap(),
    );
    compare(
        "UTF-8 replace",
        500,
        |s| string(s).replace(&String::from("λ"), &String::from("world")),
        |s| ubi::ubi_substitute(string(s), "λ".into(), "world".into()).unwrap(),
    );
    let values: Vec<_> = (0i32..4096)
        .map(|x| x.wrapping_mul(1640531527) % 100000)
        .collect();
    let numbers = |s| {
        let mut xs = black_box(&values).clone();
        xs[0] = s;
        xs
    };
    compare(
        "sort 4096",
        120,
        |s| {
            let mut xs = numbers(s);
            xs.sort_unstable();
            xs
        },
        |s| ubi::ubi_sortNumbers(numbers(s)).unwrap(),
    );
    compare(
        "JSON encode",
        120,
        |s| serde_json::to_string(&numbers(s)).unwrap(),
        |s| ubi::ubi_encodeNumbers(numbers(s)).unwrap().unwrap(),
    );
    let json = serde_json::to_string(&values).unwrap();
    let wire = |s: i32| {
        let mut t = black_box(&json).clone();
        t.replace_range(1..2, if s % 2 == 0 { "1" } else { "2" });
        t
    };
    compare(
        "JSON decode",
        100,
        |s| serde_json::from_str::<Vec<i32>>(&wire(s)).unwrap(),
        |s| ubi::ubi_decodeNumbers(wire(s)).unwrap().unwrap(),
    );
}
