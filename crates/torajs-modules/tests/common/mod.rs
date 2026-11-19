//! Shared fixtures: a recording host, graphs from adjacency lists and
//! the slices a machine borrows.

#![allow(dead_code)]

use torajs_modules::eval::{Edge, Graph, Host, Machine, Unit, UnitState};

/// A thrown value: equal handles stand for the same object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thrown(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ev {
    Exec(u32),
    ExecAsync(u32),
    Settle(u32, Result<(), Thrown>),
}

/// Records every effect; `throws` lists modules whose body throws.
#[derive(Debug, Default)]
pub struct Rec {
    pub log: Vec<Ev>,
    pub throws: Vec<u32>,
    pub next: u32,
}

impl Rec {
    pub fn take(&mut self) -> Vec<Ev> {
        std::mem::take(&mut self.log)
    }
}

impl Host for Rec {
    type Error = Thrown;
    fn execute(&mut self, unit: u32) -> Result<(), Thrown> {
        self.log.push(Ev::Exec(unit));
        if self.throws.contains(&unit) {
            self.next += 1;
            return Err(Thrown(self.next));
        }
        Ok(())
    }
    fn execute_async(&mut self, unit: u32) {
        self.log.push(Ev::ExecAsync(unit));
    }
    fn settle(&mut self, unit: u32, result: Result<(), Thrown>) {
        self.log.push(Ev::Settle(unit, result));
    }
}

/// A graph from adjacency lists: `adj[i]` lists the imports of module
/// `i` in source order; a negative entry `-(t + 1)` is a deferred import
/// of `t`.
pub struct Fixture {
    pub units: Vec<Unit>,
    pub edges: Vec<Edge>,
}

impl Fixture {
    pub fn new(adj: &[&[i64]], tla: &[u32]) -> Self {
        let mut units = Vec::new();
        let mut edges = Vec::new();
        for (i, reqs) in adj.iter().enumerate() {
            units.push(Unit {
                first_edge: edges.len() as u32,
                edge_count: reqs.len() as u32,
                has_tla: tla.contains(&(i as u32)),
            });
            for &r in *reqs {
                edges.push(if r < 0 {
                    Edge {
                        target: (-r - 1) as u32,
                        deferred: true,
                    }
                } else {
                    Edge {
                        target: r as u32,
                        deferred: false,
                    }
                });
            }
        }
        Self { units, edges }
    }

    pub fn graph(&self) -> Graph<'_> {
        Graph::new(&self.units, &self.edges).unwrap()
    }
}

/// The slices a machine borrows.
pub struct Store {
    pub states: Vec<UnitState<Thrown>>,
    pub stack: Vec<u32>,
    pub queue: Vec<u32>,
    pub marks: Vec<u32>,
}

impl Store {
    pub fn new(f: &Fixture) -> Self {
        Self::with(f, UnitState::linked)
    }

    pub fn with(f: &Fixture, init: fn() -> UnitState<Thrown>) -> Self {
        let n = f.units.len();
        Self {
            states: (0..n).map(|_| init()).collect(),
            stack: vec![0; n],
            queue: vec![0; n],
            marks: vec![0; f.graph().marks_len()],
        }
    }

    pub fn machine(&mut self) -> Machine<'_, Thrown> {
        Machine::new(
            &mut self.states,
            &mut self.stack,
            &mut self.queue,
            &mut self.marks,
        )
    }
}
