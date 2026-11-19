//! Evaluation of graphs without top-level await.

mod common;

use common::{Ev, Fixture, Rec, Store, Thrown};
use torajs_modules::eval::{AsyncOrder, Edge, EvalError, Graph, Status, Unit};

const A: u32 = 0;
const B: u32 = 1;
const C: u32 = 2;

// the specification's simple module graph: A imports B, B imports C
#[test]
fn linear_graph_runs_in_post_order() {
    let f = Fixture::new(&[&[1], &[2], &[]], &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut machine = st.machine();
    assert_eq!(machine.evaluate(&f.graph(), &mut rec, A), Ok(A));
    assert_eq!(
        rec.take(),
        [Ev::Exec(C), Ev::Exec(B), Ev::Exec(A), Ev::Settle(A, Ok(()))]
    );
    for (i, s) in machine.states().iter().enumerate() {
        assert_eq!(s.status(), Status::Evaluated);
        assert_eq!(s.cycle_root(), Some(i as u32));
        assert_eq!(s.error(), None);
        assert_eq!(s.async_order(), AsyncOrder::Unset);
    }
    assert!(machine.states()[A as usize].has_top_capability());
    assert!(!machine.states()[B as usize].has_top_capability());
}

// B throws after C succeeded: A and B record the error, C does not
#[test]
fn linear_graph_error_is_recorded_on_the_stack() {
    let f = Fixture::new(&[&[1], &[2], &[]], &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec {
        throws: vec![B],
        ..Rec::default()
    };
    let mut machine = st.machine();
    machine.evaluate(&f.graph(), &mut rec, A).unwrap();
    let e = Thrown(1);
    assert_eq!(
        rec.take(),
        [Ev::Exec(C), Ev::Exec(B), Ev::Settle(A, Err(e))]
    );
    let s = machine.states();
    assert_eq!(s[A as usize].error(), Some(&e));
    assert_eq!(s[B as usize].error(), Some(&e));
    assert_eq!(s[C as usize].error(), None);
    assert!(s.iter().all(|s| s.status() == Status::Evaluated));

    // evaluating B again reports the stored error and runs nothing
    assert_eq!(machine.evaluate(&f.graph(), &mut rec, B), Ok(B));
    assert_eq!(rec.take(), [Ev::Settle(B, Err(e))]);
}

// the specification's cyclic graph: A imports B and C, B imports A
#[test]
fn cycle_shares_one_root() {
    let f = Fixture::new(&[&[1, 2], &[0], &[]], &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut machine = st.machine();
    machine.evaluate(&f.graph(), &mut rec, A).unwrap();
    assert_eq!(
        rec.take(),
        [Ev::Exec(B), Ev::Exec(C), Ev::Exec(A), Ev::Settle(A, Ok(()))]
    );
    let s = machine.states();
    assert_eq!(s[A as usize].cycle_root(), Some(A));
    assert_eq!(s[B as usize].cycle_root(), Some(A));
    assert_eq!(s[C as usize].cycle_root(), Some(C));
    // after Evaluate, [[DFSAncestorIndex]] is the root's DFS index
    assert_eq!(s[A as usize].dfs_ancestor_index(), Some(0));
    assert_eq!(s[B as usize].dfs_ancestor_index(), Some(0));
    assert_eq!(s[C as usize].dfs_ancestor_index(), Some(2));

    // Evaluate on another member returns the root's existing promise
    assert_eq!(machine.evaluate(&f.graph(), &mut rec, B), Ok(A));
    assert!(rec.take().is_empty());
}

// A throws in the cyclic graph: A and B fail, C is left evaluated
#[test]
fn cycle_error_reaches_every_member() {
    let f = Fixture::new(&[&[1, 2], &[0], &[]], &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec {
        throws: vec![A],
        ..Rec::default()
    };
    let mut machine = st.machine();
    machine.evaluate(&f.graph(), &mut rec, A).unwrap();
    let e = Thrown(1);
    assert_eq!(
        rec.take(),
        [Ev::Exec(B), Ev::Exec(C), Ev::Exec(A), Ev::Settle(A, Err(e))]
    );
    let s = machine.states();
    assert_eq!(s[A as usize].error(), Some(&e));
    assert_eq!(s[B as usize].error(), Some(&e));
    assert_eq!(s[C as usize].error(), None);
    assert_eq!(machine.evaluate(&f.graph(), &mut rec, B), Ok(B));
    assert_eq!(rec.take(), [Ev::Settle(B, Err(e))]);
}

// the entry imports x then y dynamically; x and y import each other and
// y throws. Both imports reject with the one error.
#[test]
fn scc_error_is_one_object() {
    const MAIN: u32 = 0;
    const X: u32 = 1;
    const Y: u32 = 2;
    let f = Fixture::new(&[&[], &[2], &[1]], &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec {
        throws: vec![Y],
        ..Rec::default()
    };
    let mut machine = st.machine();
    machine.evaluate(&f.graph(), &mut rec, MAIN).unwrap();
    rec.take();
    machine.evaluate(&f.graph(), &mut rec, X).unwrap();
    machine.evaluate(&f.graph(), &mut rec, Y).unwrap();
    let e = Thrown(1);
    assert_eq!(
        rec.take(),
        [Ev::Exec(Y), Ev::Settle(X, Err(e)), Ev::Settle(Y, Err(e))]
    );
}

// main imports a then b; a imports c; b imports x; x and y import each
// other. Bodies run in depth-first post-order with siblings in source
// order, and y, first reached through its partner x, runs before x.
#[test]
fn siblings_and_cycle_member_run_in_post_order() {
    const MAIN: u32 = 0;
    const MA: u32 = 1;
    const MB: u32 = 2;
    const MC: u32 = 3;
    const X: u32 = 4;
    const Y: u32 = 5;
    let f = Fixture::new(&[&[1, 2], &[3], &[4], &[], &[5], &[4]], &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut machine = st.machine();
    machine.evaluate(&f.graph(), &mut rec, MAIN).unwrap();
    assert_eq!(
        rec.take(),
        [
            Ev::Exec(MC),
            Ev::Exec(MA),
            Ev::Exec(Y),
            Ev::Exec(X),
            Ev::Exec(MB),
            Ev::Exec(MAIN),
            Ev::Settle(MAIN, Ok(()))
        ]
    );
    assert_eq!(machine.states()[Y as usize].cycle_root(), Some(X));
}

// test262 module-code/verify-dfs.js: the entry imports A and B, both
// import the entry, and A starts import() of B while it runs. The
// dynamic import is served after the static evaluation and runs nothing.
#[test]
fn dynamic_import_does_not_preempt_dfs_order() {
    const ENTRY: u32 = 0;
    const FA: u32 = 1;
    const FB: u32 = 2;
    let f = Fixture::new(&[&[1, 2], &[0], &[0]], &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut machine = st.machine();
    machine.evaluate(&f.graph(), &mut rec, ENTRY).unwrap();
    assert_eq!(
        rec.take(),
        [
            Ev::Exec(FA),
            Ev::Exec(FB),
            Ev::Exec(ENTRY),
            Ev::Settle(ENTRY, Ok(()))
        ]
    );
    // import('./verify-dfs-b_FIXTURE.js') resolves to the entry's promise
    assert_eq!(machine.evaluate(&f.graph(), &mut rec, FB), Ok(ENTRY));
    assert!(rec.take().is_empty());
}

#[test]
fn evaluated_dependency_is_not_run_again() {
    let f = Fixture::new(&[&[1], &[2], &[]], &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut machine = st.machine();
    machine.evaluate(&f.graph(), &mut rec, C).unwrap();
    machine.evaluate(&f.graph(), &mut rec, A).unwrap();
    assert_eq!(
        rec.take(),
        [
            Ev::Exec(C),
            Ev::Settle(C, Ok(())),
            Ev::Exec(B),
            Ev::Exec(A),
            Ev::Settle(A, Ok(()))
        ]
    );
    // a second Evaluate of a settled root changes nothing
    assert_eq!(machine.evaluate(&f.graph(), &mut rec, A), Ok(A));
    assert!(rec.take().is_empty());
}

// a dependency that recorded an error fails a later importer without
// running it
#[test]
fn failed_dependency_fails_a_later_importer() {
    let f = Fixture::new(&[&[1], &[2], &[]], &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec {
        throws: vec![C],
        ..Rec::default()
    };
    let mut machine = st.machine();
    machine.evaluate(&f.graph(), &mut rec, C).unwrap();
    machine.evaluate(&f.graph(), &mut rec, A).unwrap();
    let e = Thrown(1);
    assert_eq!(
        rec.take(),
        [Ev::Exec(C), Ev::Settle(C, Err(e)), Ev::Settle(A, Err(e))]
    );
    let s = machine.states();
    assert_eq!(s[A as usize].error(), Some(&e));
    assert_eq!(s[B as usize].error(), Some(&e));
}

#[test]
fn deferred_edge_is_not_entered() {
    let f = Fixture::new(&[&[-2, 2], &[], &[]], &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut machine = st.machine();
    machine.evaluate(&f.graph(), &mut rec, A).unwrap();
    assert_eq!(
        rec.take(),
        [Ev::Exec(C), Ev::Exec(A), Ev::Settle(A, Ok(()))]
    );
    assert_eq!(machine.states()[B as usize].status(), Status::Linked);
}

#[test]
fn deep_chain_does_not_recurse() {
    let n = 200_000u32;
    let adj: Vec<Vec<i64>> = (0..n)
        .map(|i| {
            if i + 1 < n {
                vec![i64::from(i) + 1]
            } else {
                vec![]
            }
        })
        .collect();
    let refs: Vec<&[i64]> = adj.iter().map(Vec::as_slice).collect();
    let f = Fixture::new(&refs, &[]);
    let mut st = Store::new(&f);
    let mut rec = Rec::default();
    let mut machine = st.machine();
    machine.evaluate(&f.graph(), &mut rec, 0).unwrap();
    let log = rec.take();
    assert_eq!(log.len(), n as usize + 1);
    assert_eq!(log[0], Ev::Exec(n - 1));
    assert_eq!(log[n as usize - 1], Ev::Exec(0));
}

#[test]
fn graph_indices_are_checked() {
    let unit = |first_edge, edge_count| Unit {
        first_edge,
        edge_count,
        has_tla: false,
    };
    let e = |target| Edge {
        target,
        deferred: false,
    };
    assert_eq!(
        Graph::new(&[unit(0, 1)], &[e(1)]).err(),
        Some(EvalError::UnitOutOfRange)
    );
    assert_eq!(
        Graph::new(&[unit(0, 2)], &[e(0)]).err(),
        Some(EvalError::EdgeRange)
    );
    assert_eq!(
        Graph::new(&[unit(u32::MAX, 2)], &[e(0)]).err(),
        Some(EvalError::EdgeRange)
    );
    // overlapping ranges
    assert_eq!(
        Graph::new(&[unit(0, 2), unit(1, 1)], &[e(0), e(1)]).err(),
        Some(EvalError::EdgeRange)
    );
    // a module without edges may name any start
    assert!(Graph::new(&[unit(9, 0), unit(0, 1)], &[e(0)]).is_ok());
}

#[test]
fn machine_inputs_are_checked() {
    let f = Fixture::new(&[&[1], &[]], &[]);
    let g = f.graph();
    let mut rec = Rec::default();

    let mut st = Store::new(&f);
    assert_eq!(
        st.machine().evaluate(&g, &mut rec, 2),
        Err(EvalError::UnitOutOfRange)
    );

    st.stack.pop();
    assert_eq!(
        st.machine().evaluate(&g, &mut rec, 0),
        Err(EvalError::Workspace)
    );

    let mut st = Store::new(&f);
    st.marks.clear();
    assert_eq!(
        st.machine().evaluate(&g, &mut rec, 0),
        Err(EvalError::Workspace)
    );

    let mut st = Store::new(&f);
    st.states.pop();
    assert_eq!(
        st.machine().evaluate(&g, &mut rec, 0),
        Err(EvalError::StateCount)
    );
    assert!(rec.take().is_empty());
}
