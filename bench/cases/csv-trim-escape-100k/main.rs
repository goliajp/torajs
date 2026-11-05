fn row_len<'a>(line: &'a str, last: &mut &'a str) -> i64 {
    let mut total: i64 = 0;
    for part in line.split(',') {
        let t = part.trim();
        total += t.len() as i64;
        *last = t;
    }
    total
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut total: i64 = 0;
    let mut last: &str = "";
    let n: i64 = args.next().unwrap().parse().unwrap();
    for _ in 0..n {
        total += row_len("  alpha , beta , gamma , delta , epsilon , zeta  ", &mut last);
    }
    println!("{}", total);
    println!("[{}]", last);
}
