#[derive(Clone, Copy)]
enum Elem {
    Int(i64),
    Null,
    Undefined,
    Hole,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let pool: i64 = args.next().unwrap().parse().unwrap();
    let mut arr: Vec<Elem> = vec![Elem::Hole; pool as usize];
    for j in 0..pool {
        if j % 13 == 0 {
            continue;
        }
        arr[j as usize] = if j % 5 == 0 {
            Elem::Null
        } else if j % 11 == 0 {
            Elem::Undefined
        } else {
            Elem::Int(j)
        };
    }
    let mut total: i64 = 0;
    for i in 0..n {
        match arr[(i % pool) as usize] {
            Elem::Int(v) => total = total + v,
            Elem::Null => total = total + 0,
            Elem::Undefined | Elem::Hole => {}
        }
    }
    println!("{}", total);
}
