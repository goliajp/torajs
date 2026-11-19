# torajs-modules

State machines for ECMAScript module graphs, for `no_std` Rust with no
dependencies and no allocator.

- Link of Cyclic Module Records (ECMA-262): unlinked modules link a
  strongly connected component at a time, and a failed link unlinks the
  modules that were still linking so it can be retried
- Evaluate of Cyclic Module Records: modules run in
  depth-first post-order of their imports, a strongly connected
  component finishes as one, and an error thrown while a component is
  evaluating is recorded on every member as the same value
- top-level await: a module with it is started asynchronously, its
  importers wait, and when it completes the importers that are ready run
  in the order the specification fixes; a rejection reaches every
  waiting importer once
- deferred imports (the import-defer proposal): evaluation does not
  enter a deferred module but evaluates, in its place, the asynchronous
  dependencies that GatherAsynchronousTransitiveDependencies finds when
  the importer is entered; `evaluate_sync` evaluates a deferred module on
  first access when ReadyForSyncExecution holds
- repeated `Evaluate()` calls return the promise of the component's
  cycle root and run nothing again

The module graph, every module's state and the work areas are slices
the caller provides; the traversal keeps explicit stacks in them, so a
deep graph does not use the native stack. Running a module body and
settling the promise that `Evaluate()` returns are calls into a
caller-supplied `Host`.

## Usage

```rust
use torajs_modules::eval::{Machine, Edge, Graph, Host, Unit, UnitState};

// module 0 imports module 1
let units = [
    Unit { first_edge: 0, edge_count: 1, has_tla: false },
    Unit { first_edge: 1, edge_count: 0, has_tla: false },
];
let edges = [Edge { target: 1, deferred: false }];
let graph = Graph::new(&units, &edges)?;

struct Log(Vec<u32>);
impl Host for Log {
    type Error = ();
    fn execute(&mut self, unit: u32) -> Result<(), ()> {
        self.0.push(unit);
        Ok(())
    }
    fn execute_async(&mut self, _unit: u32) {}
    fn settle(&mut self, _unit: u32, _result: Result<(), ()>) {}
}

let mut states = [UnitState::linked(), UnitState::linked()];
let (mut stack, mut queue, mut marks) = ([0; 2], [0; 2], [0; 1]);
let mut machine = Machine::new(&mut states, &mut stack, &mut queue, &mut marks);
let mut host = Log(Vec::new());
machine.evaluate(&graph, &mut host, 0)?;
assert_eq!(host.0, [1, 0]);
# Ok::<(), torajs_modules::eval::EvalError>(())
```

## API

| item | specification |
|---|---|
| `Machine::link` | Link (§16.2.1.6.1.2), InnerModuleLinking |
| `Machine::evaluate` | Evaluate (§16.2.1.6.1.3), InnerModuleEvaluation, ExecuteAsyncModule |
| `Machine::async_fulfilled` | AsyncModuleExecutionFulfilled, GatherAvailableAncestors |
| `Machine::async_rejected` | AsyncModuleExecutionRejected |
| `Machine::evaluate_sync` | EvaluateModuleSync, ReadyForSyncExecution (import-defer proposal) |

Indices and slice lengths that do not fit the graph are answered with
an `EvalError`, never a panic.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
