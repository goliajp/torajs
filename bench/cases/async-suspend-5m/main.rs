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

// async function step(i) { await null; return i * 3 + 1 } as its frame and
// state machine: state 0 queues its own resumption and suspends, state 1
// settles the result promise and finishes
struct StepFrame {
    state: u8,
    i: i64,
    ret: usize,
}

// the module body as an async state machine; state 1 resumes after the await
struct MainFrame {
    state: u8,
    n: i64,
    i: i64,
    total: i64,
    awaiting: usize,
}

struct Rt {
    jobs: VecDeque<Job>,
    promises: Slab<Promise>,
    steps: Slab<StepFrame>,
    main: MainFrame,
}

fn step_step(rt: &mut Rt, env: usize, _v: i64) {
    let f = &mut rt.steps.items[env];
    if f.state == 0 {
        f.state = 1;
        rt.jobs.push_back(Job {
            f: step_step,
            env,
            v: 0,
        });
        return;
    }
    let (ret, r) = (f.ret, f.i * 3 + 1);
    rt.steps.release(env);
    rt.promise_resolve(ret, r);
    rt.promise_release(ret);
}

fn step_call(rt: &mut Rt, i: i64) -> usize {
    let ret = rt.promise_new(2);
    let f = rt.steps.alloc(StepFrame { state: 0, i, ret });
    step_step(rt, f, 0);
    ret
}

fn main_step(rt: &mut Rt, _env: usize, v: i64) {
    let f = &mut rt.main;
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
    let f = &mut rt.main;
    if f.i < f.n {
        let i = f.i;
        let p = step_call(rt, i);
        rt.main.awaiting = p;
        rt.main.state = 1;
        rt.promise_react(p, main_step, 0);
        return;
    }
    println!("{}", f.total);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let mut rt = Rt {
        jobs: VecDeque::new(),
        promises: Slab::new(),
        steps: Slab::new(),
        main: MainFrame {
            state: 0,
            n,
            i: 0,
            total: 0,
            awaiting: 0,
        },
    };
    main_step(&mut rt, 0, 0);
    rt.run_microtasks();
}
