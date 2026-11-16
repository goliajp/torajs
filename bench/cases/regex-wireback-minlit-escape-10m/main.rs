// hand-written matcher for /x/, not a regex engine
fn find(s: &[u8]) -> Option<(usize, usize)> {
    let a = s.iter().position(|&b| b == b'x')?;
    Some((a, a + 1))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut total: i64 = 0;
    let n: i64 = args.next().unwrap().parse().unwrap();
    let s = args.next().unwrap();
    for _ in 0..n {
        if let Some((a, b)) = find(s.as_bytes()) {
            // the match array's group 0 is a fresh string in js too
            let m0 = s[a..b].to_string();
            total += 1 + a as i64 + m0.len() as i64 + s.len() as i64;
        }
    }
    println!("{}", total);
}
