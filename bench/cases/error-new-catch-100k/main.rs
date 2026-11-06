struct Fail {
    message: String,
}

fn raise(i: i64) -> Result<i64, Fail> {
    Err(Fail {
        message: format!("err{}", i),
    })
}

fn trial(i: i64) -> i64 {
    match raise(i) {
        Ok(v) => v,
        Err(e) => e.message.len() as i64,
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let mut total: i64 = 0;
    for i in 0..n {
        total = total + trial(i);
    }
    println!("{}", total);
}
