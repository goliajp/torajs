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
