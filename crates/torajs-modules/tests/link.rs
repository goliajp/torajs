//! Linking: the specification's examples, failure and retry, deferred
//! edges, and linking followed by evaluation.

mod common;

use common::{Ev, Fixture, Rec, Store};
use torajs_modules::eval::{EvalError, LinkError, Linker, Status, UnitState};

const A: u32 = 0;
const B: u32 = 1;
const C: u32 = 2;

/// Records InitializeEnvironment calls; modules in `fails` throw.
#[derive(Debug, Default)]
struct Env {
    log: Vec<u32>,
    fails: Vec<u32>,
}

impl Linker for Env {
    type Error = &'static str;
    fn initialize_environment(&mut self, unit: u32) -> Result<(), &'static str> {
        self.log.push(unit);
        if self.fails.contains(&unit) {
            Err("SyntaxError")
        } else {
            Ok(())
        }
    }
}

fn statuses(st: &Store) -> Vec<Status> {
    st.states.iter().map(UnitState::status).collect()
}

// the specification's cyclic graph: A imports B and C, B imports A
#[test]
fn cycle_links_as_one_component() {
    let f = Fixture::new(&[&[1, 2], &[0], &[]], &[]);
    let mut st = Store::with(&f, UnitState::unlinked);
    let mut env = Env::default();
    assert_eq!(st.machine().link(&f.graph(), &mut env, A), Ok(()));
    assert_eq!(env.log, [B, C, A]);
    assert_eq!(statuses(&st), [Status::Linked; 3]);
}

// A fails to resolve an import from C: A and B go back to unlinked, C
// stays linked, and a retry links only what is left
#[test]
fn failed_link_unlinks_the_stack_and_can_be_retried() {
    let f = Fixture::new(&[&[1, 2], &[0], &[]], &[]);
    let mut st = Store::with(&f, UnitState::unlinked);
    let mut env = Env {
        fails: vec![A],
        ..Env::default()
    };
    assert_eq!(
        st.machine().link(&f.graph(), &mut env, A),
        Err(LinkError::Thrown("SyntaxError"))
    );
    assert_eq!(
        statuses(&st),
        [Status::Unlinked, Status::Unlinked, Status::Linked]
    );
    env.fails.clear();
    env.log.clear();
    assert_eq!(st.machine().link(&f.graph(), &mut env, A), Ok(()));
    assert_eq!(env.log, [B, A]);
    assert_eq!(statuses(&st), [Status::Linked; 3]);
}

// the specification's simple graph: linking C succeeds, B fails
#[test]
fn linear_failure_keeps_the_finished_dependency() {
    let f = Fixture::new(&[&[1], &[2], &[]], &[]);
    let mut st = Store::with(&f, UnitState::unlinked);
    let mut env = Env {
        fails: vec![B],
        ..Env::default()
    };
    assert!(st.machine().link(&f.graph(), &mut env, A).is_err());
    assert_eq!(env.log, [C, B]);
    assert_eq!(
        statuses(&st),
        [Status::Unlinked, Status::Unlinked, Status::Linked]
    );
}

#[test]
fn deferred_edges_are_linked() {
    let f = Fixture::new(&[&[-2], &[2], &[]], &[]);
    let mut st = Store::with(&f, UnitState::unlinked);
    let mut env = Env::default();
    st.machine().link(&f.graph(), &mut env, A).unwrap();
    assert_eq!(env.log, [C, B, A]);
}

#[test]
fn link_then_evaluate() {
    let f = Fixture::new(&[&[1, 2], &[0], &[]], &[]);
    let g = f.graph();
    let mut st = Store::with(&f, UnitState::unlinked);
    let mut rec = Rec::default();
    let mut env = Env::default();
    let mut m = st.machine();
    assert_eq!(m.evaluate(&g, &mut rec, A), Err(EvalError::NotLinked));
    m.link(&g, &mut env, A).unwrap();
    m.evaluate(&g, &mut rec, A).unwrap();
    assert_eq!(
        rec.take(),
        [Ev::Exec(B), Ev::Exec(C), Ev::Exec(A), Ev::Settle(A, Ok(()))]
    );
    // linking an evaluated graph again does nothing
    env.log.clear();
    m.link(&g, &mut env, A).unwrap();
    assert!(env.log.is_empty());
}

// a module linked on its own is not visited again by a later link, and a
// later module importing a linked one links on its own
#[test]
fn linked_modules_are_not_visited_again() {
    let f = Fixture::new(&[&[1], &[2], &[]], &[]);
    let mut st = Store::with(&f, UnitState::unlinked);
    let mut env = Env::default();
    st.machine().link(&f.graph(), &mut env, B).unwrap();
    st.machine().link(&f.graph(), &mut env, A).unwrap();
    assert_eq!(env.log, [C, B, A]);
}

// evaluation stops at an unlinked dependency
#[test]
fn unlinked_dependency_is_reported() {
    let f = Fixture::new(&[&[1], &[]], &[]);
    let mut st = Store::new(&f);
    st.states[1] = UnitState::unlinked();
    let mut rec = Rec::default();
    assert_eq!(
        st.machine().evaluate(&f.graph(), &mut rec, A),
        Err(EvalError::NotLinked)
    );
    assert!(rec.take().is_empty());
}

#[test]
fn deep_chain_links_without_recursion() {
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
    let mut st = Store::with(&f, UnitState::unlinked);
    let mut env = Env::default();
    st.machine().link(&f.graph(), &mut env, 0).unwrap();
    assert_eq!(env.log.len(), n as usize);
    assert_eq!(env.log[0], n - 1);
}

#[test]
fn link_inputs_are_checked() {
    let f = Fixture::new(&[&[]], &[]);
    let mut st = Store::with(&f, UnitState::unlinked);
    let mut env = Env::default();
    let err = st.machine().link(&f.graph(), &mut env, 1).unwrap_err();
    assert_eq!(err, LinkError::Invalid(EvalError::UnitOutOfRange));
    let source = std::error::Error::source(&err).map(ToString::to_string);
    assert_eq!(source, Some(EvalError::UnitOutOfRange.to_string()));
}
