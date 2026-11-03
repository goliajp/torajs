# torajs-core

**Workspace-internal** — the torajs compiler. Not a publishable crate.

`torajs-core` owns the **entire compilation pipeline** that the `tr`
CLI invokes.

## Pipeline

```
.ts source
    │
    ▼
 lexer.rs        →  tokens
    │
    ▼
 parser.rs       →  AST (ast.rs)
    │
    ▼
 modules.rs      →  module-resolved AST
    │
    ▼
 check.rs        →  type-checked AST
    │
    ▼
 ssa_lower.rs    →  SSA IR (ssa.rs)
    │
    ▼
 torajs-egraph → torajs-codegen → torajs-obj / torajs-link  →  native binary
```

## Module table

| Module | Role |
| --- | --- |
| `ssa_lower.rs` | AST → SSA lowering. Visits each AST node, emits SSA instructions, handles closure capture, async/await, exception throw-check insertion, type-narrowing, monomorphization, native error throws, intrinsic dispatch. |
| `ast.rs` | AST node types + visitor + debug printing + transforms (desugar_classes / desugar_for_of / etc.). |
| `check.rs` | Type checker. Bidirectional with full ES type-system semantics. |
| `parser.rs` | Recursive-descent TS parser. |
| `staticlibs.rs` | The runtime staticlib list the runtime image is built from (paths published by `build.rs`). |
| `lexer.rs` | Tokenizer (UTF-8 + ES identifier rules). |
| `formatter.rs` | `tr fmt` source formatter. |
| `ssa.rs` | SSA IR types + builder helpers. |
| `linter.rs` | `tr lint` linter. |
| `modules.rs` | Module resolution + import graph. |

## Other (smaller) modules

`spans.rs`, `messages.rs`, `text.rs`, `hir_pp.rs`, ...

## Embedded staticlib chain

At `tr build` time the in-house linker reads the runtime image: the
Rust staticlibs, preprocessed when `torajs-cli` is compiled from the
paths this crate's `build.rs` publishes, in the order
`runtime_staticlib_envs!` in `staticlibs.rs` lists them. This crate
itself embeds no runtime staticlib.

## License

Workspace-internal. License headers per `MIT OR Apache-2.0`
following the rest of the torajs workspace; the crate is NOT
published to crates.io (`publish = false`).
