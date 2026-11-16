struct Match<'a> {
    index: usize,
    m0: String,
    input: &'a str,
}

// hand-written matcher for /x/, not a regex engine
fn find(s: &str) -> Option<Match<'_>> {
    let a = s.as_bytes().iter().position(|&b| b == b'x')?;
    Some(Match {
        index: a,
        // the match array's group 0 is a fresh string in js too
        m0: s[a..a + 1].to_string(),
        input: s,
    })
}

fn sum(table: &[Option<Match<'_>>], count: usize) -> i64 {
    let mut t: i64 = 0;
    for m in table[..count].iter().flatten() {
        t += (m.index + m.m0.len() + m.input.len()) as i64;
    }
    t
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: usize = args.next().unwrap().parse().unwrap();
    let s = args.next().unwrap();
    let mut table: Vec<Option<Match<'_>>> = (0..1024).map(|_| None).collect();
    let mut total: i64 = 0;
    for i in 0..n {
        table[i & 1023] = find(&s);
        if i & 1023 == 1023 {
            total += sum(&table, 1024);
        }
    }
    total += sum(&table, n & 1023);
    println!("{}", total);
}
