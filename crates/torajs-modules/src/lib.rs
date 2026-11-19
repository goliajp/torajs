//! Dependency-free state machines for ECMAScript module graphs, for
//! `no_std` targets.
//!
//! The crate implements the algorithms that ECMA-262 gives Cyclic Module
//! Records: linking a module graph one strongly connected component at a
//! time, and evaluating a linked module graph in depth-first post-order,
//! with strongly connected components evaluated and failed as one, and
//! with modules that use top-level await executed asynchronously and
//! their importers resumed in the order the specification fixes.
//!
//! The crate has no dependencies and never allocates. The module graph,
//! every module's state and the work areas are slices the caller
//! provides, and the effects of linking and evaluation (initializing a
//! module's environment, running a module body, settling the promise that
//! `Evaluate()` returns) are calls into a caller-supplied
//! [`Linker`](eval::Linker) and [`Host`](eval::Host).
//!
//! # Modules
//!
//! | module | contents |
//! |---|---|
//! | [`eval`] | [`Graph`](eval::Graph), [`UnitState`](eval::UnitState) and [`Machine`](eval::Machine), whose methods run Link, Evaluate and their subroutines |
//!
//! # Example
//!
//! ```
//! use torajs_modules::eval::{Machine, Edge, Graph, Host, Unit, UnitState};
//!
//! // module 0 imports module 1
//! let units = [
//!     Unit { first_edge: 0, edge_count: 1, has_tla: false },
//!     Unit { first_edge: 1, edge_count: 0, has_tla: false },
//! ];
//! let edges = [Edge { target: 1, deferred: false }];
//! let graph = Graph::new(&units, &edges)?;
//!
//! struct Log(Vec<u32>);
//! impl Host for Log {
//!     type Error = ();
//!     fn execute(&mut self, unit: u32) -> Result<(), ()> {
//!         self.0.push(unit);
//!         Ok(())
//!     }
//!     fn execute_async(&mut self, _unit: u32) {}
//!     fn settle(&mut self, _unit: u32, _result: Result<(), ()>) {}
//! }
//!
//! let mut states = [UnitState::linked(), UnitState::linked()];
//! let (mut stack, mut queue, mut marks) = ([0; 2], [0; 2], [0; 1]);
//! let mut machine = Machine::new(&mut states, &mut stack, &mut queue, &mut marks);
//! let mut host = Log(Vec::new());
//! machine.evaluate(&graph, &mut host, 0)?;
//! assert_eq!(host.0, [1, 0]);
//! # Ok::<(), torajs_modules::eval::EvalError>(())
//! ```

#![no_std]
#![forbid(unsafe_code)]

pub mod eval;
