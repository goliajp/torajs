use std::cell::{OnceCell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

// a callback is a closure over its own environment, shared by the queue
// entries that hold it
type Callback = Rc<RefCell<dyn FnMut(&mut Loop, i64)>>;

struct Loop {
    queue: VecDeque<(Callback, i64)>,
}

impl Loop {
    fn set_immediate(&mut self, f: Callback, arg: i64) {
        self.queue.push_back((f, arg));
    }

    // each turn runs the immediates queued before it began
    fn run_immediates(&mut self) {
        while !self.queue.is_empty() {
            for _ in 0..self.queue.len() {
                let (f, arg) = self.queue.pop_front().unwrap();
                (f.borrow_mut())(self, arg);
            }
        }
    }
}

fn chain(lp: &mut Loop, n: i64) {
    // the closure's binding to itself; weak so the closure does not keep
    // itself alive once the queue lets go of it
    let me: Rc<OnceCell<Weak<RefCell<dyn FnMut(&mut Loop, i64)>>>> = Rc::new(OnceCell::new());
    let mut total: i64 = 0;
    let this = me.clone();
    let step: Callback = Rc::new(RefCell::new(move |lp: &mut Loop, i: i64| {
        total = total + i;
        if i + 1 < n {
            lp.set_immediate(this.get().unwrap().upgrade().unwrap(), i + 1);
        } else {
            println!("{}", total);
        }
    }));
    me.set(Rc::downgrade(&step)).ok().unwrap();
    lp.set_immediate(step, 0);
}

fn main() {
    let n: i64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut lp = Loop {
        queue: VecDeque::new(),
    };
    chain(&mut lp, n);
    lp.run_immediates();
}
