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

// async function later(v) { await null; return v } as its frame and state
// machine: state 0 queues its own resumption and suspends, state 1 settles
// the result promise and finishes
struct LaterFrame {
    state: u8,
    v: i64,
    ret: usize,
}

fn later_step(rt: &mut Rt, env: usize, _v: i64) {
    let f = &mut rt.laters.items[env];
    if f.state == 0 {
        f.state = 1;
        rt.jobs.push_back(Job {
            f: later_step,
            env,
            v: 0,
        });
        return;
    }
    let (ret, r) = (f.ret, f.v);
    rt.laters.release(env);
    rt.promise_resolve(ret, r);
    rt.promise_release(ret);
}

fn later_call(rt: &mut Rt, v: i64) -> usize {
    let ret = rt.promise_new(2);
    let f = rt.laters.alloc(LaterFrame { state: 0, v, ret });
    later_step(rt, f, 0);
    ret
}

// async function run(n) as its frame and state machine; state 1 resumes
// after the await, and the return settles the result promise
struct RunFrame {
    state: u8,
    n: i64,
    i: i64,
    total: i64,
    awaiting: usize,
    ret: usize,
}

struct Rt {
    jobs: VecDeque<Job>,
    promises: Slab<Promise>,
    laters: Slab<LaterFrame>,
    runs: Slab<RunFrame>,
}

fn run_step(rt: &mut Rt, env: usize, v: i64) {
    let f = &mut rt.runs.items[env];
    match f.state {
        0 => {
            f.total = 0;
            f.i = 0;
        }
        _ => {
            let awaiting = f.awaiting;
            f.total = f.total + v;
            f.i = f.i + 1;
            rt.promise_release(awaiting);
        }
    }
    let f = &mut rt.runs.items[env];
    if f.i < f.n {
        let i = f.i;
        let p = later_call(rt, i);
        let next = promise_then::<Add1>(rt, p);
        rt.promise_release(p);
        let f = &mut rt.runs.items[env];
        f.awaiting = next;
        f.state = 1;
        rt.promise_react(next, run_step, env);
        return;
    }
    let (ret, total) = (f.ret, f.total);
    rt.runs.release(env);
    rt.promise_resolve(ret, total);
    rt.promise_release(ret);
}

fn run_call(rt: &mut Rt, n: i64) -> usize {
    let ret = rt.promise_new(2);
    let f = rt.runs.alloc(RunFrame {
        state: 0,
        n,
        i: 0,
        total: 0,
        awaiting: 0,
        ret,
    });
    run_step(rt, f, 0);
    ret
}

// the module body's continuation after `await run(n)`
fn print_job(rt: &mut Rt, env: usize, v: i64) {
    println!("{}", v);
    rt.promise_release(env);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let mut rt = Rt {
        jobs: VecDeque::new(),
        promises: Slab::new(),
        laters: Slab::new(),
        runs: Slab::new(),
    };
    let ret = run_call(&mut rt, n);
    rt.promise_react(ret, print_job, ret);
    rt.run_microtasks();
}
