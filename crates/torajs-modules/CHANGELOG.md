# Changelog

All notable changes to `torajs-modules` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `eval`: `Graph`, `Unit` and `Edge`, a module graph over caller-supplied
  slices with checked indices.
- `eval`: `UnitState`, `Status` and `AsyncOrder`, the per-module fields of
  a Cyclic Module Record.
- `eval`: `Machine::evaluate`, Evaluate and InnerModuleEvaluation without
  recursion, over a caller-supplied `Host`; `EvalError` for input that
  does not fit the graph.
- `eval`: `Machine::async_fulfilled` and `Machine::async_rejected`, the
  completion of a module with top-level await: ready importers run in
  [[AsyncEvaluationOrder]], a rejection reaches each waiting importer
  once. Async parent registrations are kept in one word per edge.
- `eval`: `Machine::evaluate_sync` and `SyncError`, the import-defer
  proposal's EvaluateModuleSync with ReadyForSyncExecution.
- `eval`: deferred requests take part in evaluation as the import-defer
  proposal specifies: the importer's evaluation list holds, in place of
  the deferred module, the modules GatherAsynchronousTransitiveDependencies
  finds when the importer is entered, and leaves out modules already in
  it. `Graph::marks_len` gives the size of `marks`, which now also holds
  those modules and their registrations.
- `eval`: `Machine::link`, `Linker` and `LinkError`, Link and
  InnerModuleLinking without recursion; `Status::Unlinked`,
  `Status::Linking` and `UnitState::unlinked`.
