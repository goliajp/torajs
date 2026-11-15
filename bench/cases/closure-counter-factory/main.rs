use std::cell::Cell;
use std::hint::black_box;
use std::rc::Rc;

// the captured, written binding is a shared, refcounted cell; the
// closure is boxed behind a vtable, as a JS closure value is
#[inline(never)]
fn make_counter(start: i64, step: i64) -> Box<dyn Fn() -> i64> {
    let c = Rc::new(Cell::new(start));
    Box::new(move || {
        c.set(c.get() + step);
        c.get()
    })
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let step: i64 = args.next().unwrap().parse().unwrap();
    let mut total: i64 = 0;
    for i in 0..n {
        let inc = black_box(make_counter(i, step));
        inc();
        total += inc();
    }
    println!("{}", total);
}
