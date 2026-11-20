fn main() {
    let prefix = "  Hello42 word  ";
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let tail = args.next().unwrap();
    // prefix + tail is loop-invariant: built once before the loop, and it
    // outlives the ring, so every slot borrows the same string
    let s = [prefix, tail.as_str()].concat();
    let mut ring: [&str; 8] = [""; 8];
    let mut total: i64 = 0;
    for i in 0..n {
        total += s.as_bytes()[(i & 15) as usize] as i64;
        ring[(i & 7) as usize] = &s;
    }
    println!("{}", total);
    println!("{}", ring[((n - 1) & 7) as usize]);
}
