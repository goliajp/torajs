//! Overloaded top-level functions: the signatures a caller sees.

use std::collections::HashMap;

use torajs_core::ast::{Ast, Stmt};
use torajs_core::parser::{DocTables, StmtGap};

use super::model;
use super::scan::Src;

/// The overload signatures of each overloaded top-level function. In
/// TypeScript the signatures are what a caller sees; the implementation
/// after them is not part of the export face.
pub(super) struct Overloads {
    /// implementation statement -> its signature statements
    by_impl: HashMap<usize, Vec<usize>>,
}

impl Overloads {
    pub fn of(ast: &Ast, tables: &DocTables, src: &Src) -> Self {
        let mut sigs: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut by_impl = HashMap::new();
        for (gi, g) in tables.stmt_gaps.iter().enumerate() {
            let d = match &ast.stmts[g.stmt] {
                Stmt::ExportDecl { inner: Some(d), .. } => &**d,
                s => s,
            };
            match d {
                Stmt::Block(b) if b.is_empty() => {
                    if let Some(name) = signature_name(src, g) {
                        sigs.entry(name).or_default().push(gi);
                    }
                }
                Stmt::FnDecl { name, .. } => {
                    if let Some(list) = sigs.remove(name.as_str()) {
                        by_impl.insert(gi, list);
                    }
                }
                _ => {}
            }
        }
        Overloads { by_impl }
    }

    pub fn of_impl(&self, gi: usize) -> Option<&[usize]> {
        self.by_impl.get(&gi).map(Vec::as_slice)
    }
}

/// The function name of a top-level statement that is an overload
/// signature (`[export] function f(…): T;`).
fn signature_name<'a>(src: &Src<'a>, g: &StmtGap) -> Option<&'a str> {
    let (mut k, end) = (src.tok_at(g.start), src.tok_at(g.end));
    if src.t(k) == "export" {
        k += 1;
    }
    k = model::keyword_at(src, k, end);
    if src.t(k) != "function" {
        return None;
    }
    k += 1;
    if src.t(k) == "*" {
        k += 1;
    }
    Some(src.t(k))
}
