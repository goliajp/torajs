//! Evaluation of a linked module graph (ECMA-262 §16.2.1.6.1.3,
//! Evaluate of Cyclic Module Records, and its subroutines), and the
//! import-defer proposal's synchronous evaluation of a deferred module;
//! also Link (§16.2.1.6.1.2), which shares the module states.
//!
//! A [`Machine`] borrows the caller's per-module [`UnitState`]s and work
//! areas and runs the specification's algorithms over a [`Graph`]. The
//! traversal keeps explicit stacks in the work areas, so a deep graph
//! does not use the native stack. Running module code and settling
//! promises are calls into a [`Host`].
//!
//! The specification's [[AsyncParentModules]] lists are not stored as
//! lists: each entry of an importer's evaluation list has one word in
//! the caller's `marks` slice that records whether, and in which order,
//! the importer was registered as an async parent of that module (or of
//! its cycle root). Finding a module's async parents scans those words,
//! which costs O(units + [`Graph::marks_len`]) per module whose
//! completion releases its importers.
//!
//! An evaluation list leaves out modules already in it, as the
//! import-defer proposal specifies; checking a request against the
//! earlier ones costs O(requests) per request. Gathering the
//! asynchronous dependencies of a deferred request walks the graph from
//! its target, O(units + edges) per deferred request.

mod asynchronous;
mod gather;
mod graph;
mod inner;
mod link;
mod slots;
mod state;
mod sync;

pub use graph::{Edge, Graph, MAX_EDGES, MAX_UNITS, Unit};
pub use link::{LinkError, Linker};
pub use state::{AsyncOrder, Status, UnitState};
pub use sync::SyncError;

use core::fmt;

/// The effects of evaluation, supplied by the caller.
pub trait Host {
    /// A handle to a thrown value. Every module that records an error
    /// receives a clone of the same handle, so a reference-counted handle
    /// keeps one thrown object shared by a whole strongly connected
    /// component.
    type Error: Clone;

    /// Runs the body of a module without top-level await
    /// (ExecuteModule with no capability).
    ///
    /// # Errors
    ///
    /// The value the module body threw.
    fn execute(&mut self, unit: u32) -> Result<(), Self::Error>;

    /// Starts the body of a module with top-level await
    /// (ExecuteAsyncModule). When the body's promise settles, the caller
    /// reports it with [`Machine::async_fulfilled`] or
    /// [`Machine::async_rejected`].
    fn execute_async(&mut self, unit: u32);

    /// Settles the promise of the [[TopLevelCapability]] held by `unit`,
    /// the promise that `Evaluate()` returned. Called at most once per
    /// module.
    fn settle(&mut self, unit: u32, result: Result<(), Self::Error>);
}

/// Bad input to a [`Machine`] or a [`Graph`]: an index, a slice length or
/// a call that does not fit the state it is made in.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EvalError {
    /// The graph has more modules or edges than the crate can index.
    GraphTooLarge,
    /// A module's edge range overlaps another's, is out of order, or ends
    /// past the edge slice.
    EdgeRange,
    /// A module index is not below the number of modules.
    UnitOutOfRange,
    /// The number of states differs from the number of modules.
    StateCount,
    /// A work area is shorter than the graph needs.
    Workspace,
    /// A module that has to be linked is not.
    NotLinked,
    /// The call does not fit the module's state, such as reporting the
    /// completion of a module that is not executing asynchronously.
    UnexpectedState,
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::GraphTooLarge => "module graph too large",
            Self::EdgeRange => "module edge range out of order or out of bounds",
            Self::UnitOutOfRange => "module index out of range",
            Self::StateCount => "state count differs from module count",
            Self::Workspace => "work area too short",
            Self::NotLinked => "module not linked",
            Self::UnexpectedState => "call does not fit the module's state",
        })
    }
}

impl core::error::Error for EvalError {}

/// The evaluation state of a module graph for one thread of execution,
/// over slices the caller owns.
///
/// - `states`: one [`UnitState`] per module, each starting as
///   [`UnitState::linked`]
/// - `stack`, `queue`: work areas of at least one word per module; their
///   contents do not matter between calls
/// - `marks`: at least [`Graph::marks_len`] words, all zero before the
///   first evaluation and kept between calls
///
/// All persistent state lives in `states` and `marks`, so a `Machine` can
/// be dropped and made again over the same slices between calls.
#[derive(Debug)]
pub struct Machine<'a, E> {
    states: &'a mut [UnitState<E>],
    stack: &'a mut [u32],
    queue: &'a mut [u32],
    marks: &'a mut [u32],
    // IncrementModuleAsyncEvaluationCount
    async_counter: u32,
    // order of async parent registrations, so a rejection visits parents
    // in the order they were appended; counted from `marks` on the first
    // evaluation, which knows the graph
    registrations: Option<u32>,
}

impl<'a, E: Clone> Machine<'a, E> {
    /// Wraps the caller's state and work areas. Lengths are checked
    /// against the graph on each call.
    pub fn new(
        states: &'a mut [UnitState<E>],
        stack: &'a mut [u32],
        queue: &'a mut [u32],
        marks: &'a mut [u32],
    ) -> Self {
        // the counters only need to exceed every number still in use
        let async_counter = states
            .iter()
            .filter_map(|s| match s.async_order {
                AsyncOrder::Order(n) => Some(n + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        Self {
            states,
            stack,
            queue,
            marks,
            async_counter,
            registrations: None,
        }
    }

    /// The state of every module.
    pub fn states(&self) -> &[UnitState<E>] {
        self.states
    }

    /// The state of `unit`, if it exists.
    pub fn state(&self, unit: u32) -> Option<&UnitState<E>> {
        self.states.get(unit as usize)
    }

    /// Evaluate() (ECMA-262 §16.2.1.6.1.3) on `unit`.
    ///
    /// Returns the module that holds the [[TopLevelCapability]] for this
    /// evaluation, whose promise is the result of `Evaluate()`: the cycle
    /// root of `unit` once it has been evaluated, `unit` otherwise. When
    /// that module already held a capability, nothing runs and the
    /// existing promise is the result. Otherwise the module now holds
    /// one and [`Host::settle`] is called for it, during this call when
    /// evaluation finishes synchronously, or later from
    /// [`Machine::async_fulfilled`] or [`Machine::async_rejected`].
    ///
    /// # Errors
    ///
    /// [`EvalError`] for indices or slice lengths that do not fit
    /// `graph`, [`EvalError::NotLinked`] for an unlinked module, and
    /// [`EvalError::UnexpectedState`] when the state of `unit` says it is
    /// being traversed. When a dependency turns out to be unlinked
    /// partway, the modules visited so far are left as they are.
    pub fn evaluate<H: Host<Error = E>>(
        &mut self,
        graph: &Graph<'_>,
        host: &mut H,
        unit: u32,
    ) -> Result<u32, EvalError> {
        self.check(graph)?;
        let mut m = self.index(unit)?;
        let s = &self.states[m as usize];
        match s.status {
            Status::Linked => {}
            Status::EvaluatingAsync | Status::Evaluated => m = s.scc_root(m),
            Status::Evaluating => return Err(EvalError::UnexpectedState),
            Status::Unlinked | Status::Linking => return Err(EvalError::NotLinked),
        }
        if self.states[m as usize].has_top_capability {
            return Ok(m);
        }
        if self.registrations.is_none() {
            let last = slots::Slots::new(*graph, self.marks)
                .map(|(_, slot, _)| self.marks[slot] >> 1)
                .max();
            self.registrations = Some(last.unwrap_or(0));
        }
        self.states[m as usize].has_top_capability = true;
        let mut scc = 0;
        match self.inner_evaluation(graph, host, m, &mut scc) {
            inner::Outcome::Normal => {
                if self.states[m as usize].status == Status::Evaluated {
                    host.settle(m, Ok(()));
                }
            }
            inner::Outcome::Invalid(err) => return Err(err),
            inner::Outcome::Thrown(e) => {
                for &r in &self.stack[..scc] {
                    let rs = &mut self.states[r as usize];
                    rs.status = Status::Evaluated;
                    rs.error = Some(e.clone());
                }
                host.settle(m, Err(e));
            }
        }
        Ok(m)
    }

    fn check(&self, graph: &Graph<'_>) -> Result<(), EvalError> {
        let n = graph.len();
        if self.states.len() != n {
            return Err(EvalError::StateCount);
        }
        if self.stack.len() < n || self.queue.len() < n || self.marks.len() < graph.marks_len() {
            return Err(EvalError::Workspace);
        }
        Ok(())
    }

    fn index(&self, unit: u32) -> Result<u32, EvalError> {
        if (unit as usize) < self.states.len() {
            Ok(unit)
        } else {
            Err(EvalError::UnitOutOfRange)
        }
    }
}
