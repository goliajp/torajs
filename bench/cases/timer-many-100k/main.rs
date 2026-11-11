use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;
use std::time::{Duration, Instant};

// nothing holds a timer after it is set, so the heap keeps them by value
struct Timer {
    when: u64,
    seq: u64,
    f: fn(&mut State, i64),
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

struct State {
    start: Instant,
    heap: BinaryHeap<Reverse<Timer>>,
    next_seq: u64,
    n: i64,
    total: i64,
    fired: i64,
}

impl State {
    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn set_timeout(&mut self, f: fn(&mut State, i64), delay: u64, arg: i64) {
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
            (t.f)(self, t.arg);
        }
    }
}

fn fire(s: &mut State, i: i64) {
    s.total = s.total + i;
    s.fired = s.fired + 1;
    if s.fired == s.n {
        println!("{}", s.total);
    }
}

fn main() {
    let n: i64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut s = State {
        start: Instant::now(),
        heap: BinaryHeap::new(),
        next_seq: 0,
        n,
        total: 0,
        fired: 0,
    };
    let mut i = 0;
    while i < n {
        s.set_timeout(fire, 1 + ((i * 7919) % 4) as u64, i);
        i = i + 1;
    }
    s.run_timers();
}
