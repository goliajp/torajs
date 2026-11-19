//! Evaluation with top-level await: the specification's asynchronous
//! cyclic graph step by step, its failure variant, the order in which
//! importers resume, and rejection order.

mod common;

use common::{Ev, Fixture, Rec, Store, Thrown};
use torajs_modules::eval::{AsyncOrder, EvalError, Status};

const A: u32 = 0;
const B: u32 = 1;
const C: u32 = 2;
const D: u32 = 3;
const E: u32 = 4;
const F: u32 = 5;

// the specification's asynchronous cyclic graph: A imports B and C, B
// imports D, C imports D and E, D imports A; every module has top-level
// await. F, outside the cycle, imports C.
fn figure() -> Fixture {
    Fixture::new(&[&[1, 2], &[3], &[3, 4], &[0], &[], &[2]], &[A, B, C, D, E])
}

#[test]
fn async_cycle_follows_the_specification_tables() {
    let f = figure();
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    assert_eq!(m.evaluate(&g, &mut rec, A), Ok(A));
    assert_eq!(rec.take(), [Ev::ExecAsync(D), Ev::ExecAsync(E)]);

    // module fields after the initial Evaluate() call
    let s = m.states();
    let col = |u: u32| {
        let s = &s[u as usize];
        (
            s.dfs_ancestor_index(),
            s.status(),
            s.async_order(),
            s.pending_async_deps(),
        )
    };
    use AsyncOrder::Order;
    use Status::EvaluatingAsync as EA;
    assert_eq!(col(A), (Some(0), EA, Order(4), Some(2)));
    assert_eq!(col(B), (Some(0), EA, Order(1), Some(1)));
    assert_eq!(col(C), (Some(0), EA, Order(3), Some(2)));
    assert_eq!(col(D), (Some(0), EA, Order(0), Some(0)));
    assert_eq!(col(E), (Some(4), EA, Order(2), Some(0)));
    assert_eq!(s[F as usize].status(), Status::Linked);

    // E finishes: C waits for D only
    m.async_fulfilled(&g, &mut rec, E).unwrap();
    assert!(rec.take().is_empty());
    assert_eq!(m.states()[E as usize].status(), Status::Evaluated);
    assert_eq!(m.states()[E as usize].async_order(), AsyncOrder::Done);
    assert_eq!(m.states()[C as usize].pending_async_deps(), Some(1));

    // D finishes: B (order 1) starts before C (order 3)
    m.async_fulfilled(&g, &mut rec, D).unwrap();
    assert_eq!(rec.take(), [Ev::ExecAsync(B), Ev::ExecAsync(C)]);
    assert_eq!(m.states()[B as usize].pending_async_deps(), Some(0));
    assert_eq!(m.states()[C as usize].pending_async_deps(), Some(0));

    // C finishes, then B: A starts
    m.async_fulfilled(&g, &mut rec, C).unwrap();
    assert!(rec.take().is_empty());
    assert_eq!(m.states()[A as usize].pending_async_deps(), Some(1));
    m.async_fulfilled(&g, &mut rec, B).unwrap();
    assert_eq!(rec.take(), [Ev::ExecAsync(A)]);

    // A finishes: the promise Evaluate() returned resolves
    m.async_fulfilled(&g, &mut rec, A).unwrap();
    assert_eq!(rec.take(), [Ev::Settle(A, Ok(()))]);
    assert!(
        m.states()[..5]
            .iter()
            .all(|s| s.status() == Status::Evaluated
                && s.async_order() == AsyncOrder::Done
                && s.error().is_none())
    );

    // a finished evaluation does not take a second completion report
    assert_eq!(
        m.async_fulfilled(&g, &mut rec, A),
        Err(EvalError::UnexpectedState)
    );
}

#[test]
fn async_cycle_failure_reaches_the_root_once() {
    let f = figure();
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, A).unwrap();
    m.async_fulfilled(&g, &mut rec, E).unwrap();
    m.async_fulfilled(&g, &mut rec, D).unwrap();
    rec.take();

    // C fails before B finishes: C and A record the error, A rejects
    let err = Thrown(7);
    m.async_rejected(&g, &mut rec, C, err).unwrap();
    assert_eq!(rec.take(), [Ev::Settle(A, Err(err))]);
    let s = m.states();
    assert_eq!(s[C as usize].error(), Some(&err));
    assert_eq!(s[A as usize].error(), Some(&err));
    assert_eq!(s[A as usize].status(), Status::Evaluated);
    assert_eq!(s[B as usize].status(), Status::EvaluatingAsync);

    // B finishes: A's root has an error, so nothing more runs
    m.async_fulfilled(&g, &mut rec, B).unwrap();
    assert!(rec.take().is_empty());
    assert_eq!(m.states()[B as usize].error(), None);
    // neither completion counts down A: the rejection of C does not, and
    // B skips an ancestor whose root failed (the non-normative tables in
    // the specification show 1 and 0 here; the algorithm keeps 2)
    assert_eq!(m.states()[A as usize].pending_async_deps(), Some(2));

    // a later importer of B gets the root's error
    assert_eq!(m.evaluate(&g, &mut rec, B), Ok(A));
    assert!(rec.take().is_empty());
    assert_eq!(m.evaluate(&g, &mut rec, F), Ok(F));
    assert_eq!(rec.take(), [Ev::Settle(F, Err(err))]);

    // completion reports for modules that already failed are ignored
    assert_eq!(m.async_fulfilled(&g, &mut rec, C), Ok(()));
    assert_eq!(m.async_rejected(&g, &mut rec, A, Thrown(8)), Ok(()));
    assert!(rec.take().is_empty());
}

// an importer evaluated while the cycle is still running waits on the
// cycle root, not on the member it imports
#[test]
fn later_importer_waits_on_the_cycle_root() {
    let f = figure();
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, A).unwrap();
    assert_eq!(m.evaluate(&g, &mut rec, F), Ok(F));
    rec.take();
    assert_eq!(m.states()[F as usize].pending_async_deps(), Some(1));
    assert_eq!(m.states()[F as usize].status(), Status::EvaluatingAsync);
    for u in [E, D, C, B] {
        m.async_fulfilled(&g, &mut rec, u).unwrap();
    }
    rec.take();
    m.async_fulfilled(&g, &mut rec, A).unwrap();
    assert_eq!(
        rec.take(),
        [Ev::Settle(A, Ok(())), Ev::Exec(F), Ev::Settle(F, Ok(()))]
    );
}

// the entry imports a and b, both with top-level await, and the
// synchronous s; the entry itself has top-level await and awaits
// import() of d. a and b start, s runs, and the entry resumes only after
// both finished.
#[test]
fn sibling_modules_with_top_level_await_interleave() {
    const MAIN: u32 = 0;
    const SA: u32 = 1;
    const SB: u32 = 2;
    const SS: u32 = 3;
    const SD: u32 = 4;
    let f = Fixture::new(&[&[1, 2, 3], &[], &[], &[], &[]], &[MAIN, SA, SB]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, MAIN).unwrap();
    assert_eq!(
        rec.take(),
        [Ev::ExecAsync(SA), Ev::ExecAsync(SB), Ev::Exec(SS)]
    );
    assert_eq!(m.states()[MAIN as usize].pending_async_deps(), Some(2));
    m.async_fulfilled(&g, &mut rec, SA).unwrap();
    assert!(rec.take().is_empty());
    m.async_fulfilled(&g, &mut rec, SB).unwrap();
    assert_eq!(rec.take(), [Ev::ExecAsync(MAIN)]);
    // the entry's body reaches `await import("./d.ts")`
    assert_eq!(m.evaluate(&g, &mut rec, SD), Ok(SD));
    assert_eq!(rec.take(), [Ev::Exec(SD), Ev::Settle(SD, Ok(()))]);
    m.async_fulfilled(&g, &mut rec, MAIN).unwrap();
    assert_eq!(rec.take(), [Ev::Settle(MAIN, Ok(()))]);
}

// the entry imports a and b, both with top-level await, then the
// synchronous s. a and b start in the first pass and s runs in it too,
// before either finishes; the entry runs once both have finished, in
// whichever order they finish.
#[test]
fn async_siblings_start_before_a_synchronous_sibling_runs() {
    const MAIN: u32 = 0;
    const SA: u32 = 1;
    const SB: u32 = 2;
    const SS: u32 = 3;
    let f = Fixture::new(&[&[1, 2, 3], &[], &[], &[]], &[SA, SB]);
    let g = f.graph();
    for (first, second) in [(SA, SB), (SB, SA)] {
        let mut st = Store::new(&f);
        let mut rec = Rec::default();
        let mut m = st.machine();
        m.evaluate(&g, &mut rec, MAIN).unwrap();
        assert_eq!(
            rec.take(),
            [Ev::ExecAsync(SA), Ev::ExecAsync(SB), Ev::Exec(SS)]
        );
        assert_eq!(m.states()[SS as usize].status(), Status::Evaluated);
        assert_eq!(m.states()[MAIN as usize].status(), Status::EvaluatingAsync);
        m.async_fulfilled(&g, &mut rec, first).unwrap();
        assert!(rec.take().is_empty());
        m.async_fulfilled(&g, &mut rec, second).unwrap();
        assert_eq!(rec.take(), [Ev::Exec(MAIN), Ev::Settle(MAIN, Ok(()))]);
    }
}

// a synchronous importer of an asynchronous module runs when it finishes
// and its throw rejects it
#[test]
fn synchronous_importer_of_async_module() {
    let f = Fixture::new(&[&[1], &[]], &[B]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, A).unwrap();
    assert_eq!(rec.take(), [Ev::ExecAsync(B)]);
    assert_eq!(m.states()[A as usize].status(), Status::EvaluatingAsync);
    assert_eq!(m.states()[A as usize].async_order(), AsyncOrder::Order(1));
    m.async_fulfilled(&g, &mut rec, B).unwrap();
    assert_eq!(rec.take(), [Ev::Exec(A), Ev::Settle(A, Ok(()))]);

    let mut st = Store::new(&f);
    let mut rec = Rec {
        throws: vec![A],
        ..Rec::default()
    };
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, A).unwrap();
    m.async_fulfilled(&g, &mut rec, B).unwrap();
    assert_eq!(
        rec.take(),
        [Ev::ExecAsync(B), Ev::Exec(A), Ev::Settle(A, Err(Thrown(1)))]
    );
    assert_eq!(m.states()[A as usize].error(), Some(&Thrown(1)));
    assert_eq!(m.states()[B as usize].error(), None);
}

// a chain of synchronous importers all run on one completion, lowest
// [[AsyncEvaluationOrder]] first
#[test]
fn ready_ancestors_run_in_async_order() {
    // 0 imports 1 and 3, 1 imports 2, 2 has top-level await, 3 imports 2
    let f = Fixture::new(&[&[1, 3], &[2], &[], &[2]], &[2]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, 0).unwrap();
    assert_eq!(rec.take(), [Ev::ExecAsync(2)]);
    m.async_fulfilled(&g, &mut rec, 2).unwrap();
    assert_eq!(
        rec.take(),
        [Ev::Exec(1), Ev::Exec(3), Ev::Exec(0), Ev::Settle(0, Ok(()))]
    );
}

// the rejection reaches each importer's promise before that importer's
// own importers, and siblings in the order they were registered
#[test]
fn rejection_visits_parents_depth_first_in_registration_order() {
    const R: u32 = 0;
    const P1: u32 = 1;
    const P2: u32 = 2;
    const Q: u32 = 3;
    let f = Fixture::new(&[&[], &[0], &[0], &[1]], &[R]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, P1).unwrap();
    m.evaluate(&g, &mut rec, P2).unwrap();
    m.evaluate(&g, &mut rec, Q).unwrap();
    assert_eq!(rec.take(), [Ev::ExecAsync(R)]);
    let err = Thrown(3);
    m.async_rejected(&g, &mut rec, R, err).unwrap();
    assert_eq!(
        rec.take(),
        [
            Ev::Settle(P1, Err(err)),
            Ev::Settle(Q, Err(err)),
            Ev::Settle(P2, Err(err))
        ]
    );
}

// a throw while a cycle is evaluating fails a module with top-level await
// that already started in it; its later completion is ignored
#[test]
fn started_module_in_a_failed_cycle() {
    // 0 imports 1 and 2; 1 has top-level await and imports 0; 2 imports 0
    // and throws
    let f = Fixture::new(&[&[1, 2], &[0], &[0]], &[1]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec {
        throws: vec![2],
        ..Rec::default()
    };
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, 0).unwrap();
    let err = Thrown(1);
    assert_eq!(
        rec.take(),
        [Ev::ExecAsync(1), Ev::Exec(2), Ev::Settle(0, Err(err))]
    );
    assert!(m.states().iter().all(|s| s.error() == Some(&err)));
    assert_eq!(m.async_fulfilled(&g, &mut rec, 1), Ok(()));
    assert!(rec.take().is_empty());
}

#[test]
fn completion_reports_are_checked() {
    let f = Fixture::new(&[&[1], &[]], &[B]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    // not started yet
    assert_eq!(
        m.async_fulfilled(&g, &mut rec, B),
        Err(EvalError::UnexpectedState)
    );
    m.evaluate(&g, &mut rec, A).unwrap();
    // A waits for B; it has no top-level await of its own
    assert_eq!(
        m.async_fulfilled(&g, &mut rec, A),
        Err(EvalError::UnexpectedState)
    );
    assert_eq!(
        m.async_rejected(&g, &mut rec, 2, Thrown(1)),
        Err(EvalError::UnitOutOfRange)
    );
}

// T has top-level await; P and Q import T, R imports Q. Evaluate(P) starts
// T, then Evaluate(R) registers Q and R while T still runs. Run once with
// one machine and once with a machine dropped and rebuilt between the two
// calls: the rebuilt machine has to number Q and R after P, so the
// completion runs P, Q, R and the rejection reaches P before R either way.
fn two_entries(rebuild: bool, reject: bool) -> (Vec<Ev>, [AsyncOrder; 4]) {
    const T: u32 = 0;
    const P: u32 = 1;
    const R: u32 = 3;
    let f = Fixture::new(&[&[], &[0], &[0], &[2]], &[T]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, P).unwrap();
    if rebuild {
        // the first machine is not used again; a new one starts from the
        // same slices
        m = st.machine();
    }
    m.evaluate(&g, &mut rec, R).unwrap();
    let s = m.states();
    let orders = [0, 1, 2, 3].map(|i| s[i].async_order());
    if reject {
        m.async_rejected(&g, &mut rec, T, Thrown(7)).unwrap();
    } else {
        m.async_fulfilled(&g, &mut rec, T).unwrap();
    }
    (rec.take(), orders)
}

#[test]
fn machine_rebuilt_between_calls_behaves_the_same() {
    use AsyncOrder::Order;
    const T: u32 = 0;
    const P: u32 = 1;
    const Q: u32 = 2;
    const R: u32 = 3;
    let orders = [Order(0), Order(1), Order(2), Order(3)];
    let err = Thrown(7);
    let fulfilled = vec![
        Ev::ExecAsync(T),
        Ev::Exec(P),
        Ev::Settle(P, Ok(())),
        Ev::Exec(Q),
        Ev::Exec(R),
        Ev::Settle(R, Ok(())),
    ];
    let rejected = vec![
        Ev::ExecAsync(T),
        Ev::Settle(P, Err(err)),
        Ev::Settle(R, Err(err)),
    ];
    for rebuild in [false, true] {
        assert_eq!(two_entries(rebuild, false), (fulfilled.clone(), orders));
        assert_eq!(two_entries(rebuild, true), (rejected.clone(), orders));
    }
}
