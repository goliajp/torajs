fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let heads = [args.next().unwrap(), args.next().unwrap()];
    let mut ring: Vec<String> = vec![String::new(); 8];
    let mut total: i64 = 0;
    for i in 0..n {
        // head + 'x' builds a fresh String of exactly the combined length
        let s = [heads[(i & 1) as usize].as_str(), "x"].concat();
        total += *s.as_bytes().last().unwrap() as i64;
        ring[(i & 7) as usize] = s;
    }
    println!("{}", total);
    println!("{}", ring[((n - 1) & 7) as usize]);
}
