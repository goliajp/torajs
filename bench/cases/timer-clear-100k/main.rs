use std::time::{Duration, Instant};

// the timers live in one arena and a handle is an index into it; the heap
// holds handles, and each timer records its heap slot so a clear removes
// it from the middle
struct Timer {
    when: u64,
    seq: u64,
    f: fn(&mut State, i64),
    arg: i64,
    slot: usize,
}

struct State {
    start: Instant,
    timers: Vec<Timer>,
    heap: Vec<usize>,
    n: i64,
    total: i64,
    fired: i64,
}

impl State {
    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn before(&self, a: usize, b: usize) -> bool {
        let (x, y) = (&self.timers[a], &self.timers[b]);
        (x.when, x.seq) < (y.when, y.seq)
    }

    fn place(&mut self, i: usize, h: usize) {
        self.heap[i] = h;
        self.timers[h].slot = i;
    }

    fn sift_up(&mut self, mut i: usize, h: usize) {
        while i > 0 {
            let parent = (i - 1) / 2;
            if !self.before(h, self.heap[parent]) {
                break;
            }
            self.place(i, self.heap[parent]);
            i = parent;
        }
        self.place(i, h);
    }

    fn sift_down(&mut self, mut i: usize, h: usize) {
        loop {
            let mut c = 2 * i + 1;
            if c >= self.heap.len() {
                break;
            }
            if c + 1 < self.heap.len() && self.before(self.heap[c + 1], self.heap[c]) {
                c += 1;
            }
            if !self.before(self.heap[c], h) {
                break;
            }
            self.place(i, self.heap[c]);
            i = c;
        }
        self.place(i, h);
    }

    fn heap_remove(&mut self, i: usize) {
        let last = self.heap.pop().unwrap();
        if i == self.heap.len() {
            return;
        }
        if i > 0 && self.before(last, self.heap[(i - 1) / 2]) {
            self.sift_up(i, last);
        } else {
            self.sift_down(i, last);
        }
    }

    fn set_timeout(&mut self, f: fn(&mut State, i64), delay: u64, arg: i64) -> usize {
        let h = self.timers.len();
        let when = self.now_ms() + delay;
        self.timers.push(Timer {
            when,
            seq: h as u64,
            f,
            arg,
            slot: 0,
        });
        self.heap.push(h);
        self.sift_up(self.heap.len() - 1, h);
        h
    }

    fn clear_timeout(&mut self, h: usize) {
        self.heap_remove(self.timers[h].slot);
    }

    // the loop: run the earliest timer once due, sleeping until it is
    fn run_timers(&mut self) {
        while let Some(&h) = self.heap.first() {
            let now = self.now_ms();
            let when = self.timers[h].when;
            if when > now {
                std::thread::sleep(Duration::from_millis(when - now));
                continue;
            }
            self.heap_remove(0);
            let (f, arg) = (self.timers[h].f, self.timers[h].arg);
            f(self, arg);
        }
    }
}

fn fire(s: &mut State, i: i64) {
    s.total = s.total + i;
    s.fired = s.fired + 1;
    if s.fired == s.n / 2 {
        println!("{}", s.total);
    }
}

fn main() {
    let n: i64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut s = State {
        start: Instant::now(),
        timers: Vec::new(),
        heap: Vec::new(),
        n,
        total: 0,
        fired: 0,
    };
    let mut handles = Vec::new();
    let mut i = 0;
    while i < n {
        handles.push(s.set_timeout(fire, 1 + (i % 4) as u64, i));
        i = i + 1;
    }
    let mut i = 0;
    while i < n {
        s.clear_timeout(handles[i as usize]);
        i = i + 2;
    }
    s.run_timers();
}
