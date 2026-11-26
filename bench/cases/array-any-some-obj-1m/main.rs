struct Obj {
    v: i64,
}

fn is_neg(e: &Obj) -> bool {
    e.v < 0
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    // each element is its own heap object, as each { v } is in main.ts
    let mut xs: Vec<Box<Obj>> = Vec::new();
    for i in 0..n - 1 {
        xs.push(Box::new(Obj { v: i % 100 }));
    }
    xs.push(Box::new(Obj { v: -1 }));
    let found = xs.iter().any(|e| is_neg(e));
    println!("{} {}", found, xs.len());
}
