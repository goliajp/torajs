use std::rc::Rc;

fn main() {
    let prefix = "  Hello42 word  ";
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let tail = args.next().unwrap();
    let mut ring: Vec<Rc<str>> = vec![Rc::from(""); 8];
    let mut total: i64 = 0;
    // prefix + tail is loop-invariant: built once, then every iteration
    // stores another reference to the same shared string
    let s: Rc<str> = Rc::from([prefix, tail.as_str()].concat());
    for i in 0..n {
        total += s.as_bytes()[(i & 15) as usize] as i64;
        ring[(i & 7) as usize] = Rc::clone(&s);
    }
    println!("{}", total);
    println!("{}", ring[((n - 1) & 7) as usize]);
}
