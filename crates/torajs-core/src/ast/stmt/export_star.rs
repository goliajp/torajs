/// §16.2.3 ExportFromClause — the `*` head of `export * from "m"`.
/// Kept out of `named` because the two clauses answer different
/// questions: `named` lists the names this module hands on, the star
/// says "whatever `m` hands on".
#[derive(Debug, Clone, PartialEq)]
pub enum ExportStar {
    /// `export * from "m"` — every named export of `m` except
    /// `default` becomes a named export here, under its own name. A
    /// name this module exports itself shadows the star's.
    All,
    /// `export * as ns from "m"` — `m`'s namespace object becomes one
    /// named export, spelled `ns`. `default` is NOT skipped here: the
    /// namespace object is the export, not its members.
    AsNamespace(String),
}
