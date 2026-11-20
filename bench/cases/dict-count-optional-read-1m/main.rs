use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

// 64-bit FNV-1a, the hash tr's dictionary and the C version use
struct Fnv1a(u64);

impl Default for Fnv1a {
    fn default() -> Self {
        Fnv1a(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv1a {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

struct Rec {
    key: String,
    hits: Option<i64>,
    n: i64,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let mut recs: Vec<Rec> = Vec::new();
    for i in 0..64i64 {
        if i % 3 == 0 {
            recs.push(Rec { key: format!("k{}", i), hits: None, n: i });
        } else {
            recs.push(Rec { key: format!("k{}", i), hits: Some(i), n: i });
        }
    }
    // the keys borrow the records' strings: a lookup allocates nothing
    let mut counts: HashMap<&str, i64, BuildHasherDefault<Fnv1a>> = HashMap::default();
    let mut total: i64 = 0;
    for i in 0..n {
        let r = &recs[(i & 63) as usize];
        *counts.entry(r.key.as_str()).or_insert(0) += 1;
        total = total + r.hits.unwrap_or(1) + r.n;
    }
    let mut sum: i64 = 0;
    for v in counts.values() {
        sum += v;
    }
    println!("{} {} {}", total, sum, counts.len());
}
