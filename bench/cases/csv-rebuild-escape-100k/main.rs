fn rebuild(line: &str) -> i64 {
    let mut out: Vec<String> = Vec::new();
    for part in line.split(',') {
        let mut s = String::with_capacity(part.len() + 1);
        s.push_str(part);
        s.push('|');
        out.push(s);
    }
    let mut total: i64 = 0;
    for s in &out {
        total += s.as_bytes()[0] as i64 + s.len() as i64;
    }
    total
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut total: i64 = 0;
    let n: i64 = args.next().unwrap().parse().unwrap();
    let line = args.next().unwrap();
    for _ in 0..n {
        total += rebuild(&line);
    }
    println!("{}", total);
}
