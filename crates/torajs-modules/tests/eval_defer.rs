//! Deferred modules: evaluation skips a deferred edge, and
//! `evaluate_sync` evaluates a deferred module when it is ready, refuses
//! when it is not, and reports a throw.

mod common;

use common::{Ev, Fixture, Rec, Store, Thrown};
use torajs_modules::eval::{EvalError, Status, SyncError};

const MAIN: u32 = 0;
const X: u32 = 1;
const Y: u32 = 2;
const T: u32 = 3;

// main defers x; x imports y
#[test]
fn ready_deferred_module_evaluates_synchronously() {
    let f = Fixture::new(&[&[-2], &[2], &[]], &[]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, MAIN).unwrap();
    assert_eq!(rec.take(), [Ev::Exec(MAIN), Ev::Settle(MAIN, Ok(()))]);
    assert_eq!(m.states()[X as usize].status(), Status::Linked);
    assert_eq!(m.evaluate_sync(&g, &mut rec, X), Ok(()));
    assert_eq!(
        rec.take(),
        [Ev::Exec(Y), Ev::Exec(X), Ev::Settle(X, Ok(()))]
    );
    // a second access finds it evaluated
    assert_eq!(m.evaluate_sync(&g, &mut rec, X), Ok(()));
    assert!(rec.take().is_empty());
}

// x imports t, which has top-level await
#[test]
fn deferred_module_with_async_dependency_is_not_ready() {
    let f = Fixture::new(&[&[-2], &[3], &[], &[]], &[T]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    assert_eq!(m.evaluate_sync(&g, &mut rec, X), Err(SyncError::NotReady));
    assert!(rec.take().is_empty());
    assert!(m.states().iter().all(|s| s.status() == Status::Linked));
}

// main defers x, which imports t with top-level await: main evaluates t
// eagerly in x's place and waits for it; x becomes ready once t is done
#[test]
fn async_dependency_of_deferred_module_runs_eagerly() {
    let f = Fixture::new(&[&[-2], &[3], &[], &[]], &[T]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, MAIN).unwrap();
    assert_eq!(rec.take(), [Ev::ExecAsync(T)]);
    assert_eq!(m.states()[X as usize].status(), Status::Linked);
    assert_eq!(m.states()[MAIN as usize].pending_async_deps(), Some(1));
    assert_eq!(m.evaluate_sync(&g, &mut rec, X), Err(SyncError::NotReady));
    m.async_fulfilled(&g, &mut rec, T).unwrap();
    assert_eq!(rec.take(), [Ev::Exec(MAIN), Ev::Settle(MAIN, Ok(()))]);
    assert_eq!(m.evaluate_sync(&g, &mut rec, X), Ok(()));
    assert_eq!(rec.take(), [Ev::Exec(X), Ev::Settle(X, Ok(()))]);
}

#[test]
fn throw_is_reported_every_time() {
    let f = Fixture::new(&[&[-2], &[2], &[]], &[]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec {
        throws: vec![X],
        ..Rec::default()
    };
    let mut m = st.machine();
    let e = Thrown(1);
    assert_eq!(m.evaluate_sync(&g, &mut rec, X), Err(SyncError::Thrown(e)));
    assert_eq!(m.evaluate_sync(&g, &mut rec, X), Err(SyncError::Thrown(e)));
    assert_eq!(
        rec.take(),
        [Ev::Exec(Y), Ev::Exec(X), Ev::Settle(X, Err(e))]
    );
}

// a module that is itself waiting on an asynchronous evaluation is not
// ready
#[test]
fn evaluating_module_is_not_ready() {
    let f = Fixture::new(&[&[], &[3], &[], &[]], &[T]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, X).unwrap();
    assert_eq!(m.states()[X as usize].status(), Status::EvaluatingAsync);
    assert_eq!(m.evaluate_sync(&g, &mut rec, X), Err(SyncError::NotReady));
}

// a dependency already evaluated is not walked again: its component is
// evaluated, so its own top-level await does not matter
#[test]
fn evaluated_async_dependency_does_not_block() {
    let f = Fixture::new(&[&[], &[3], &[], &[]], &[T]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, T).unwrap();
    m.async_fulfilled(&g, &mut rec, T).unwrap();
    rec.take();
    assert_eq!(m.evaluate_sync(&g, &mut rec, X), Ok(()));
    assert_eq!(rec.take(), [Ev::Exec(X), Ev::Settle(X, Ok(()))]);
}

// main has top-level await and awaits import.defer() of x, which loads x
// without evaluating it; the first property read on the namespace
// evaluates it
#[test]
fn dynamic_defer_evaluates_on_first_access() {
    let f = Fixture::new(&[&[], &[]], &[MAIN]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, MAIN).unwrap();
    // console.log("got ns") runs here, then ns.v
    assert_eq!(m.evaluate_sync(&g, &mut rec, X), Ok(()));
    m.async_fulfilled(&g, &mut rec, MAIN).unwrap();
    assert_eq!(
        rec.take(),
        [
            Ev::ExecAsync(MAIN),
            Ev::Exec(X),
            Ev::Settle(X, Ok(())),
            Ev::Settle(MAIN, Ok(()))
        ]
    );
}

// main imports t and defers x, which imports t too: t is in main's
// evaluation list once, and its rejection reaches main
#[test]
fn gathered_module_already_listed_is_not_listed_again() {
    let f = Fixture::new(&[&[3, -2], &[3], &[], &[]], &[T]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, MAIN).unwrap();
    assert_eq!(rec.take(), [Ev::ExecAsync(T)]);
    assert_eq!(m.states()[MAIN as usize].pending_async_deps(), Some(1));
    let e = Thrown(4);
    m.async_rejected(&g, &mut rec, T, e).unwrap();
    assert_eq!(rec.take(), [Ev::Settle(MAIN, Err(e))]);
    assert_eq!(m.states()[X as usize].status(), Status::Linked);
}

// y imports a then x; a defers b; b imports y; x has top-level await.
// When a is entered, y is evaluating, so the search from b stops there
// and finds nothing: a runs synchronously, and only then does x start.
// Listing x as an ordinary request of a would have started x first and
// made a wait for it.
#[test]
fn gathering_stops_at_a_module_being_evaluated() {
    const GY: u32 = 0;
    const GA: u32 = 1;
    const GX: u32 = 2;
    const GB: u32 = 3;
    let f = Fixture::new(&[&[1, 2], &[-4], &[], &[0]], &[GX]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, GY).unwrap();
    assert_eq!(rec.take(), [Ev::Exec(GA), Ev::ExecAsync(GX)]);
    assert_eq!(m.states()[GA as usize].status(), Status::Evaluated);
    assert_eq!(m.states()[GB as usize].status(), Status::Linked);
    assert_eq!(m.states()[GY as usize].pending_async_deps(), Some(1));
    m.async_fulfilled(&g, &mut rec, GX).unwrap();
    assert_eq!(rec.take(), [Ev::Exec(GY), Ev::Settle(GY, Ok(()))]);
}

// m imports e then defers d; e imports y; y imports m and x, which has
// top-level await; d imports y. The search from d runs when m is entered,
// while y is still linked, and finds x; so m waits on x directly as well
// as on e, although by the time m reaches the deferred request y is
// evaluating and a search then would stop at y.
#[test]
fn gathering_uses_the_states_at_entry() {
    const GM: u32 = 0;
    const GE: u32 = 1;
    const GD: u32 = 2;
    const GY: u32 = 3;
    const GX: u32 = 4;
    let f = Fixture::new(&[&[1, -3], &[3], &[3], &[0, 4], &[]], &[GX]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut m = st.machine();
    m.evaluate(&g, &mut rec, GM).unwrap();
    assert_eq!(rec.take(), [Ev::ExecAsync(GX)]);
    assert_eq!(m.states()[GM as usize].status(), Status::EvaluatingAsync);
    assert_eq!(m.states()[GM as usize].pending_async_deps(), Some(2));
    assert_eq!(m.states()[GD as usize].status(), Status::Linked);
    m.async_fulfilled(&g, &mut rec, GX).unwrap();
    assert_eq!(
        rec.take(),
        [
            Ev::Exec(GY),
            Ev::Exec(GE),
            Ev::Exec(GM),
            Ev::Settle(GM, Ok(()))
        ]
    );
}

#[test]
fn sync_inputs_are_checked() {
    let f = Fixture::new(&[&[], &[]], &[]);
    let g = f.graph();
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    assert_eq!(
        st.machine().evaluate_sync(&g, &mut rec, 2),
        Err(SyncError::Invalid(EvalError::UnitOutOfRange))
    );
    st.queue.clear();
    let err = st.machine().evaluate_sync(&g, &mut rec, 0).unwrap_err();
    assert_eq!(err, SyncError::Invalid(EvalError::Workspace));
    let source = std::error::Error::source(&err).map(ToString::to_string);
    assert_eq!(source, Some(EvalError::Workspace.to_string()));
}
