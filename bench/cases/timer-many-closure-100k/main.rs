use std::cell::RefCell;
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;
use std::rc::Rc;
use std::time::{Duration, Instant};

// a callback is a closure over its own environment, shared by every timer
// armed with it
type Callback = Rc<RefCell<dyn FnMut(i64)>>;

// nothing holds a timer after it is set, so the heap keeps them by value
struct Timer {
    when: u64,
    seq: u64,
    f: Callback,
    arg: i64,
}

impl PartialEq for Timer {
    fn eq(&self, other: &Self) -> bool {
        (self.when, self.seq) == (other.when, other.seq)
    }
}

impl Eq for Timer {}

impl PartialOrd for Timer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Timer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.when, self.seq).cmp(&(other.when, other.seq))
    }
}

struct Loop {
    start: Instant,
    heap: BinaryHeap<Reverse<Timer>>,
    next_seq: u64,
}

impl Loop {
    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn set_timeout(&mut self, f: Callback, delay: u64, arg: i64) {
        let when = self.now_ms() + delay;
        let seq = self.next_seq;
        self.next_seq += 1;
        self.heap.push(Reverse(Timer { when, seq, f, arg }));
    }

    // the loop: run the earliest timer once due, sleeping until it is
    fn run_timers(&mut self) {
        while let Some(Reverse(top)) = self.heap.peek() {
            let now = self.now_ms();
            if top.when > now {
                std::thread::sleep(Duration::from_millis(top.when - now));
                continue;
            }
            let Reverse(t) = self.heap.pop().unwrap();
            (t.f.borrow_mut())(t.arg);
        }
    }
}

fn arm(lp: &mut Loop, n: i64) {
    let mut total: i64 = 0;
    let mut fired: i64 = 0;
    let fire: Callback = Rc::new(RefCell::new(move |i: i64| {
        total = total + i;
        fired = fired + 1;
        if fired == n {
            println!("{}", total);
        }
    }));
    let mut i = 0;
    while i < n {
        lp.set_timeout(fire.clone(), 1 + ((i * 7919) % 4) as u64, i);
        i = i + 1;
    }
}

fn main() {
    let n: i64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut lp = Loop {
        start: Instant::now(),
        heap: BinaryHeap::new(),
        next_seq: 0,
    };
    arm(&mut lp, n);
    lp.run_timers();
}
