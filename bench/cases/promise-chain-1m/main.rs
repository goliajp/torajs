use std::collections::VecDeque;

type JobFn = fn(&mut Rt, usize, i64);

// one fifo microtask: a step function, its frame or reaction slot, a value
#[derive(Clone, Copy)]
struct Job {
    f: JobFn,
    env: usize,
    v: i64,
}

// the first reaction sits inline; only a second one spills to `rest`
struct Promise {
    rc: u32,
    fulfilled: bool,
    value: i64,
    first: Option<(JobFn, usize)>,
    rest: Vec<(JobFn, usize)>,
}

// promises and frames live in slabs and are recycled through a free list
struct Slab<T> {
    items: Vec<T>,
    free: Vec<usize>,
}

impl<T> Slab<T> {
    fn new() -> Self {
        Slab {
            items: Vec::new(),
            free: Vec::new(),
        }
    }

    fn alloc(&mut self, t: T) -> usize {
        match self.free.pop() {
            Some(id) => {
                self.items[id] = t;
                id
            }
            None => {
                self.items.push(t);
                self.items.len() - 1
            }
        }
    }

    fn release(&mut self, id: usize) {
        self.free.push(id);
    }
}

impl Rt {
    fn run_microtasks(&mut self) {
        while let Some(j) = self.jobs.pop_front() {
            (j.f)(self, j.env, j.v);
        }
    }

    fn promise_new(&mut self, rc: u32) -> usize {
        self.promises.alloc(Promise {
            rc,
            fulfilled: false,
            value: 0,
            first: None,
            rest: Vec::new(),
        })
    }

    fn promise_release(&mut self, p: usize) {
        let pr = &mut self.promises.items[p];
        pr.rc -= 1;
        if pr.rc == 0 {
            self.promises.release(p);
        }
    }

    fn promise_resolve(&mut self, p: usize, v: i64) {
        let pr = &mut self.promises.items[p];
        pr.fulfilled = true;
        pr.value = v;
        if let Some((f, env)) = pr.first.take() {
            self.jobs.push_back(Job { f, env, v });
            for (f, env) in pr.rest.drain(..) {
                self.jobs.push_back(Job { f, env, v });
            }
        }
    }

    // a settled promise queues the job now; a pending one keeps it in order
    fn promise_react(&mut self, p: usize, f: JobFn, env: usize) {
        let pr = &mut self.promises.items[p];
        if pr.fulfilled {
            self.jobs.push_back(Job {
                f,
                env,
                v: pr.value,
            });
        } else if pr.first.is_none() {
            pr.first = Some((f, env));
        } else {
            pr.rest.push((f, env));
        }
    }
}

// a then callback as a type, so each reaction job is monomorphized for it
// the way a closure passed to a generic function is
trait Handler {
    fn call(v: i64) -> i64;
}

struct Add1;

impl Handler for Add1 {
    fn call(v: i64) -> i64 {
        v + 1
    }
}

// the reaction's slot is the derived promise it settles
fn then_job<H: Handler>(rt: &mut Rt, next: usize, v: i64) {
    rt.promise_resolve(next, H::call(v));
    rt.promise_release(next);
}

// the derived promise has two owners: the caller and the pending reaction
fn promise_then<H: Handler>(rt: &mut Rt, p: usize) -> usize {
    let next = rt.promise_new(2);
    rt.promise_react(p, then_job::<H>, next);
    next
}

// the module body as an async state machine; state 1 resumes after the await
struct MainFrame {
    state: u8,
    n: i64,
    awaiting: usize,
}

struct Rt {
    jobs: VecDeque<Job>,
    promises: Slab<Promise>,
    main: MainFrame,
}

fn main_step(rt: &mut Rt, _env: usize, v: i64) {
    if rt.main.state == 0 {
        // Promise.resolve(0)
        let mut p = rt.promise_new(1);
        rt.promise_resolve(p, 0);
        for _ in 0..rt.main.n {
            let next = promise_then::<Add1>(rt, p);
            rt.promise_release(p);
            p = next;
        }
        rt.main.awaiting = p;
        rt.main.state = 1;
        rt.promise_react(p, main_step, 0);
        return;
    }
    let awaiting = rt.main.awaiting;
    rt.promise_release(awaiting);
    println!("{}", v);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let mut rt = Rt {
        jobs: VecDeque::new(),
        promises: Slab::new(),
        main: MainFrame {
            state: 0,
            n,
            awaiting: 0,
        },
    };
    main_step(&mut rt, 0, 0);
    rt.run_microtasks();
}
