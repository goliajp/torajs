struct Obj {
    v: i64,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    // each element is its own heap object, as each { v } is in main.ts
    let mut xs: Vec<Box<Obj>> = Vec::new();
    for i in 0..n {
        xs.push(Box::new(Obj { v: i % 100 }));
    }
    let mut total: i64 = 0;
    xs.iter().for_each(|e| total = total + e.v);
    println!("{} {}", total, xs.len());
}
