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

// PerformPromiseAll: remaining starts at 1 so the result cannot settle
// before every element has been subscribed
struct AllState {
    result: usize,
    values: Vec<i64>,
    remaining: usize,
}

// one element's then reaction: the resolve-element function's captures and
// the derived promise that then makes
struct ElementEnv {
    st: usize,
    index: usize,
    next: usize,
}

// the module body as an async state machine; state 1 resumes after the await
struct MainFrame {
    state: u8,
    n: i64,
    arr: Vec<usize>,
    awaiting: usize,
}

struct Rt {
    jobs: VecDeque<Job>,
    promises: Slab<Promise>,
    alls: Slab<AllState>,
    elements: Slab<ElementEnv>,
    main: MainFrame,
}

// the promise's value is the handle of the state holding the result array
fn all_settle(rt: &mut Rt, st: usize) {
    let result = rt.alls.items[st].result;
    rt.promise_resolve(result, st as i64);
    rt.promise_release(result);
}

// the resolve-element function, then the derived promise settles with its
// result, undefined
fn element_job(rt: &mut Rt, env: usize, v: i64) {
    let e = &rt.elements.items[env];
    let (st, index, next) = (e.st, e.index, e.next);
    rt.elements.release(env);
    let s = &mut rt.alls.items[st];
    s.values[index] = v;
    s.remaining -= 1;
    if s.remaining == 0 {
        all_settle(rt, st);
    }
    rt.promise_resolve(next, 0);
    rt.promise_release(next);
}

fn promise_all(rt: &mut Rt, ps: &[usize]) -> usize {
    let result = rt.promise_new(2);
    let st = rt.alls.alloc(AllState {
        result,
        values: vec![0; ps.len()],
        remaining: 1,
    });
    for (index, &p) in ps.iter().enumerate() {
        rt.alls.items[st].remaining += 1;
        // the derived promise has two owners: then's caller and the reaction
        let next = rt.promise_new(2);
        let env = rt.elements.alloc(ElementEnv { st, index, next });
        rt.promise_react(p, element_job, env);
        rt.promise_release(next);
    }
    let s = &mut rt.alls.items[st];
    s.remaining -= 1;
    if s.remaining == 0 {
        all_settle(rt, st);
    }
    result
}

fn main_step(rt: &mut Rt, _env: usize, v: i64) {
    if rt.main.state == 0 {
        let mut arr = Vec::new();
        for i in 0..rt.main.n {
            // Promise.resolve(i)
            let p = rt.promise_new(1);
            rt.promise_resolve(p, i);
            arr.push(p);
        }
        let p = promise_all(rt, &arr);
        rt.main.arr = arr;
        rt.main.awaiting = p;
        rt.main.state = 1;
        rt.promise_react(p, main_step, 0);
        return;
    }
    let awaiting = rt.main.awaiting;
    rt.promise_release(awaiting);
    let st = v as usize;
    let values = std::mem::take(&mut rt.alls.items[st].values);
    rt.alls.release(st);
    let mut total: i64 = 0;
    for i in 0..values.len() {
        total = total + values[i];
    }
    println!("{}", total);
    let arr = std::mem::take(&mut rt.main.arr);
    for p in arr {
        rt.promise_release(p);
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: i64 = args.next().unwrap().parse().unwrap();
    let mut rt = Rt {
        jobs: VecDeque::new(),
        promises: Slab::new(),
        alls: Slab::new(),
        elements: Slab::new(),
        main: MainFrame {
            state: 0,
            n,
            arr: Vec::new(),
            awaiting: 0,
        },
    };
    main_step(&mut rt, 0, 0);
    rt.run_microtasks();
}
