//! The types the program did not write, from the checker
//! (`DocTypes`): a function's return and its unannotated parameters,
//! an unannotated variable's type, and the signature of a function an
//! unannotated `const` is initialized with.

use std::cell::OnceCell;

use torajs_core::ast::{Ast, Expr, ExprId, Param, Stmt};
use torajs_core::check::DocTypes;

use super::model::{self, Node, ParamDoc};
use super::scan::Src;

/// How much of the inference runs in this process.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    /// nothing is to be inferred
    Off,
    /// only what the parsed file shows; the checker's types come from a
    /// child process (`isolate`), since a desugar or the checker may
    /// panic on a legal file and the binary aborts on a panic
    Unchecked,
    /// the checker runs here: the child process's side
    Checked,
}

pub(super) struct Inference<'a> {
    pub ast: &'a Ast,
    mode: Mode,
    /// made on the first declaration that leaves a type out
    checked: OnceCell<DocTypes>,
}

impl<'a> Inference<'a> {
    pub fn new(ast: &'a Ast, mode: Mode) -> Self {
        Inference {
            ast,
            mode,
            checked: OnceCell::new(),
        }
    }

    /// Whether a declaration asked for a type only the checker gives:
    /// the nodes are then to be made again with the checker.
    pub fn wanted(&self) -> bool {
        self.mode == Mode::Unchecked && self.checked.get().is_some()
    }

    /// The checker's types, over a copy of the file desugared as the
    /// language server's diagnostics desugar it: the checker only reads
    /// a class, a `this` or a `new` once the desugars have rewritten it.
    /// Unchecked, only what the parsed file itself shows.
    fn types(&self) -> &DocTypes {
        self.checked.get_or_init(|| {
            if self.mode != Mode::Checked {
                return DocTypes::of(self.ast, None);
            }
            let mut flat = self.ast.clone();
            let ok = torajs_core::ast::desugar_jsx(&mut flat, 0, 0, &self.ast.source).is_ok()
                && crate::check_desugar::desugar_for_check(&mut flat).is_ok();
            DocTypes::of(self.ast, ok.then_some(&flat))
        })
    }

    /// Fills in what the function declaration `d` that `n` documents
    /// leaves out, and prints the signature with it.
    pub fn function(&self, src: &Src, d: &Stmt, n: &mut Node) {
        if self.mode == Mode::Off {
            return;
        }
        let Stmt::FnDecl {
            name,
            params,
            body,
            is_generator,
            ..
        } = d
        else {
            return;
        };
        let filled = self.params(&mut n.params, params);
        if n.return_type.is_none() && !is_generator {
            let is_async = self.ast.async_fns.contains(name);
            n.return_type = self
                .types()
                .returns(self.ast, params, body, is_async, false);
            if n.return_type.is_none() && !filled {
                return;
            }
        } else if !filled {
            return;
        }
        n.signature = format!(
            "{}({}){}",
            src.slice(n.header.0, n.header.1),
            param_list(src, &n.params),
            n.return_type
                .as_ref()
                .map_or(String::new(), |r| format!(": {r}"))
        );
    }

    /// Gives the variable node `n` of the binding `name` in `d` its
    /// type, when the program wrote none; `at` is the name's token.
    pub fn variable(&self, src: &Src, d: &Stmt, at: usize, end: usize, n: &mut Node) {
        if self.mode == Mode::Off {
            return;
        }
        let Some((init, is_const)) = binding(d, &n.name) else {
            return;
        };
        let ty = match self.ast.get_expr(init) {
            Expr::ArrowFn { .. } => self.arrow(src, at, end, init, n),
            _ => self.types().binding(self.ast, init, is_const),
        };
        if let Some(t) = ty {
            n.signature = format!("{}: {t}", n.signature);
            n.ty = Some(t);
        }
    }

    /// The function type of an arrow or function expression a variable
    /// is initialized with, its header read off the tokens after the
    /// name at `at`; fills the node's parameters and return.
    fn arrow(
        &self,
        src: &Src,
        at: usize,
        end: usize,
        init: ExprId,
        n: &mut Node,
    ) -> Option<String> {
        let Expr::ArrowFn { params, body, .. } = self.ast.get_expr(init) else {
            return None;
        };
        // a generator's value is its iterator, whose type is not kept
        if self.ast.gen_fn_exprs.contains_key(&init) {
            return None;
        }
        let is_async = self.ast.async_fn_value_exprs.contains(&init);
        let mut k = at + 1;
        if src.t(k) != "=" {
            return None;
        }
        k += 1;
        if src.t(k) == "async" {
            k += 1;
        }
        if src.t(k) == "function" {
            k += 1;
            if !matches!(src.t(k), "(" | "<") {
                k += 1;
            }
        }
        let (type_params, open) = if src.t(k) == "<" {
            model::type_params(src, k - 1, end)
        } else {
            (Vec::new(), k)
        };
        let (mut docs, written) = if src.t(open) == "(" {
            let (docs, after) = model::params(src, open, end);
            (docs, model::return_type(src, after, end).0)
        } else {
            // a lone parameter without parentheses
            let p = ParamDoc {
                name: src.t(open).to_string(),
                toks: (open, open + 1, open + 1),
                ..ParamDoc::default()
            };
            (vec![p], None)
        };
        if docs.len() != params.len() {
            return None;
        }
        self.params(&mut docs, params);
        let ret = written.or_else(|| self.types().returns(self.ast, params, body, is_async, true));
        n.type_params = type_params;
        n.params = docs;
        n.return_type = ret.clone();
        let mut list = Vec::with_capacity(n.params.len());
        for p in &n.params {
            let rest = if p.rest { "..." } else { "" };
            let opt = if p.optional || p.has_default { "?" } else { "" };
            list.push(format!("{rest}{}{opt}: {}", p.name, p.ty.as_ref()?));
        }
        let tps = if n.type_params.is_empty() {
            String::new()
        } else {
            format!("<{}>", n.type_params.join(", "))
        };
        Some(format!("{tps}({}) => {}", list.join(", "), ret?))
    }

    /// Gives each unannotated parameter in `docs` the type a caller
    /// sees; true when one got one.
    fn params(&self, docs: &mut [ParamDoc], params: &[Param]) -> bool {
        if docs.len() != params.len() {
            return false;
        }
        let mut filled = false;
        for (d, p) in docs.iter_mut().zip(params) {
            if d.ty.is_none() {
                d.ty = self.types().param(self.ast, p, params);
                filled |= d.ty.is_some();
            }
        }
        filled
    }
}

/// A parameter list with each parameter the program left unannotated
/// given its type, written after the name (and its `?`).
fn param_list(src: &Src, params: &[ParamDoc]) -> String {
    let mut out = Vec::with_capacity(params.len());
    for p in params {
        let (a, mid, b) = p.toks;
        let written = src.slice(a, b);
        let annotated = mid < b && src.t(mid) == ":";
        out.push(match &p.ty {
            Some(t) if !annotated => {
                let tail = if mid < b {
                    format!(" {}", src.slice(mid, b))
                } else {
                    String::new()
                };
                format!("{}: {t}{tail}", src.slice(a, mid))
            }
            _ => written,
        });
    }
    out.join(", ")
}

/// The initializer of the binding `name` in the declaration `d`, and
/// whether the binding is a `const`.
fn binding(d: &Stmt, name: &str) -> Option<(ExprId, bool)> {
    match d {
        Stmt::LetDecl {
            name: n,
            init,
            mutable,
            is_var,
            type_ann: None,
            ..
        } if n == name => Some((*init, !mutable && !is_var)),
        Stmt::Multi(list) => list.iter().find_map(|s| binding(s, name)),
        _ => None,
    }
}
