use std::collections::VecDeque;

struct State {
    queue: VecDeque<(fn(&mut State, i64), i64)>,
    n: i64,
    total: i64,
}

impl State {
    fn set_immediate(&mut self, f: fn(&mut State, i64), arg: i64) {
        self.queue.push_back((f, arg));
    }

    // each turn runs the immediates queued before it began
    fn run_immediates(&mut self) {
        while !self.queue.is_empty() {
            for _ in 0..self.queue.len() {
                let (f, arg) = self.queue.pop_front().unwrap();
                f(self, arg);
            }
        }
    }
}

fn step(s: &mut State, i: i64) {
    s.total = s.total + i;
    if i + 1 < s.n {
        s.set_immediate(step, i + 1);
    } else {
        println!("{}", s.total);
    }
}

fn main() {
    let n: i64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut s = State {
        queue: VecDeque::new(),
        n,
        total: 0,
    };
    s.set_immediate(step, 0);
    s.run_immediates();
}
