//! Every name the window walk of [`super::writes`] answers true for
//! over one statement list, gathered in a single walk.
//!
//! A top-level binding's window is the whole program, the same list
//! for each of them, so the census asks this set instead of walking
//! the program once per binding. The catalogue is that walk's own,
//! arm for arm, asked without alias classes and without a nest: each
//! test of the asked name becomes a record of the name tested, and a
//! shape the walk answers true for whatever the name sets `any`.

use std::collections::HashSet;

use crate::ast::view_homes::stores_owned;
use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt};

#[derive(Default)]
pub(super) struct Sites<'a> {
    any: bool,
    names: HashSet<&'a str>,
}

impl<'a> Sites<'a> {
    pub(super) fn of(ast: &'a Ast, stmts: &[Stmt]) -> Self {
        let mut sites = Sites::default();
        for s in stmts {
            sites.stmt(ast, s);
        }
        sites
    }

    /// What `stmt_writes` answers for `x` over the list, asked
    /// without alias classes and without a nest.
    pub(super) fn written(&self, x: &str) -> bool {
        self.any || self.names.contains(x)
    }

    fn ident(&mut self, ast: &'a Ast, e: ExprId) {
        if let Expr::Ident(n) = ast.get_expr(e) {
            self.names.insert(n);
        }
    }

    /// The names `is_bare` answers true for at `e`.
    fn bare(&mut self, ast: &'a Ast, e: ExprId) {
        match ast.get_expr(e) {
            Expr::Ident(n) => {
                self.names.insert(n);
            }
            Expr::As { expr, .. } => self.bare(ast, *expr),
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => {
                self.bare(ast, *then_branch);
                self.bare(ast, *else_branch);
            }
            Expr::Nullish { lhs, rhs } => {
                self.bare(ast, *lhs);
                self.bare(ast, *rhs);
            }
            Expr::BinOp {
                op: BinOp::LAnd | BinOp::LOr,
                left,
                right,
            } => {
                self.bare(ast, *left);
                self.bare(ast, *right);
            }
            Expr::Sequence { right, .. } => self.bare(ast, *right),
            _ => {}
        }
    }

    /// The binding an element or property target goes through.
    fn through(&mut self, ast: &'a Ast, target: ExprId) {
        if let Expr::Index { obj, .. } | Expr::Member { obj, .. } = ast.get_expr(target) {
            self.ident(ast, *obj);
        }
    }

    fn bare_and_expr(&mut self, ast: &'a Ast, e: ExprId) {
        self.bare(ast, e);
        self.expr(ast, e);
    }

    fn expr(&mut self, ast: &'a Ast, eid: ExprId) {
        match ast.get_expr(eid) {
            Expr::Jsx(_) | Expr::ArrowFn { .. } => self.any = true,
            Expr::Call { callee, args } => {
                if let Expr::Member { obj, name } = ast.get_expr(*callee)
                    && (stores_owned(name)
                        || (name == "sort"
                            && args.first().is_some_and(
                                |a| !matches!(ast.get_expr(*a), Expr::Ident(n) if n == "undefined"),
                            )))
                {
                    self.ident(ast, *obj);
                }
                for a in args {
                    self.bare(ast, *a);
                }
                self.expr(ast, *callee);
                for a in args {
                    self.expr(ast, *a);
                }
            }
            Expr::Assign { target, value } => {
                self.through(ast, *target);
                self.ident(ast, *target);
                self.bare(ast, *value);
                self.expr(ast, *target);
                self.expr(ast, *value);
            }
            Expr::PostIncr { target, .. } => {
                self.through(ast, *target);
                self.expr(ast, *target);
            }
            Expr::Closure { captures, .. } => {
                self.names.extend(captures.iter().map(String::as_str));
            }
            Expr::Member { obj, .. } | Expr::OptChain { obj, .. } => self.expr(ast, *obj),
            Expr::Index { obj, index } | Expr::OptIndex { obj, index } => {
                self.expr(ast, *obj);
                self.expr(ast, *index);
            }
            Expr::BinOp { left, right, .. } | Expr::Sequence { left, right } => {
                self.expr(ast, *left);
                self.expr(ast, *right);
            }
            Expr::Nullish { lhs, rhs } => {
                self.expr(ast, *lhs);
                self.expr(ast, *rhs);
            }
            Expr::Unary { expr, .. }
            | Expr::TypeOf { expr }
            | Expr::Delete { expr }
            | Expr::As { expr, .. }
            | Expr::Spread { expr } => self.expr(ast, *expr),
            Expr::InstanceOf { expr, rhs } => {
                self.expr(ast, *expr);
                self.expr(ast, *rhs);
            }
            Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr(ast, *cond);
                self.expr(ast, *then_branch);
                self.expr(ast, *else_branch);
            }
            Expr::Array(els) => {
                for e in els {
                    self.bare_and_expr(ast, *e);
                }
            }
            Expr::ObjectLit { fields } => {
                for (_, e) in fields {
                    self.bare_and_expr(ast, *e);
                }
            }
            Expr::OptCall { callee, args } => {
                self.expr(ast, *callee);
                for a in args {
                    self.expr(ast, *a);
                }
            }
            Expr::New { args, .. } | Expr::Super { args } => {
                for a in args {
                    self.bare_and_expr(ast, *a);
                }
            }
            Expr::NewDynamic { callee, args } => {
                self.expr(ast, *callee);
                for a in args {
                    self.bare_and_expr(ast, *a);
                }
            }
            Expr::Ident(_)
            | Expr::UndefSlot(_)
            | Expr::Elision
            | Expr::This
            | Expr::NewTarget
            | Expr::Number(_)
            | Expr::BigInt { .. }
            | Expr::String(_)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::Uninit
            | Expr::Regex { .. } => {}
        }
    }

    fn stmts(&mut self, ast: &'a Ast, list: &[Stmt]) {
        for s in list {
            self.stmt(ast, s);
        }
    }

    fn stmt(&mut self, ast: &'a Ast, s: &Stmt) {
        match s {
            Stmt::Expr(e) | Stmt::Throw(e) => self.expr(ast, *e),
            Stmt::Yield(e) | Stmt::YieldInto { value: e, .. } => self.bare_and_expr(ast, *e),
            Stmt::Return(e) => {
                if let Some(e) = e {
                    self.bare_and_expr(ast, *e);
                }
            }
            Stmt::Break(_) | Stmt::Continue(_) => {}
            Stmt::LetDecl { init, .. } | Stmt::UsingDecl { init, .. } => {
                self.bare_and_expr(ast, *init);
            }
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr(ast, *cond);
                self.stmt(ast, then_branch);
                if let Some(e) = else_branch {
                    self.stmt(ast, e);
                }
            }
            Stmt::While { cond, body } | Stmt::DoWhile { body, cond } => {
                self.expr(ast, *cond);
                self.stmt(ast, body);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                if let Some(i) = init {
                    self.stmt(ast, i);
                }
                for e in cond.iter().chain(step) {
                    self.expr(ast, *e);
                }
                self.stmt(ast, body);
            }
            Stmt::ForOfSplitIter {
                parent, sep, body, ..
            } => {
                self.expr(ast, *parent);
                self.expr(ast, *sep);
                self.stmt(ast, body);
            }
            Stmt::ForOf {
                elem_expr, body, ..
            } => {
                self.expr(ast, *elem_expr);
                self.stmt(ast, body);
            }
            Stmt::Switch {
                scrutinee,
                cases,
                default,
                ..
            } => {
                self.expr(ast, *scrutinee);
                for c in cases {
                    self.expr(ast, c.value);
                    self.stmts(ast, &c.body);
                }
                if let Some(db) = default {
                    self.stmts(ast, db);
                }
            }
            Stmt::Try {
                body,
                catch_body,
                finally_body,
                ..
            } => {
                self.stmts(ast, body);
                self.stmts(ast, catch_body);
                if let Some(fb) = finally_body {
                    self.stmts(ast, fb);
                }
            }
            Stmt::Block(list) | Stmt::Multi(list) => self.stmts(ast, list),
            Stmt::Labeled { body, .. } => self.stmt(ast, body),
            Stmt::FnDecl { body, .. } => self.stmts(ast, body),
            Stmt::ClassDecl { methods, .. } => {
                for m in methods {
                    self.stmts(ast, &m.body);
                }
            }
            Stmt::ExportDecl { inner, .. } => {
                if let Some(s) = inner {
                    self.stmt(ast, s);
                }
            }
            Stmt::TypeDecl { .. } | Stmt::AmbientDecl { .. } | Stmt::ImportDecl { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Sites;
    use crate::ast::let_owned_elems::writes::{Query, stmt_writes};
    use crate::ast::{Ast, Expr, Stmt};
    use crate::lexer::tokenize;
    use crate::parser::parse;

    fn lifted(src: &str) -> Ast {
        let tokens = tokenize(src).expect("lex");
        let mut ast = parse(src, &tokens).expect("parse");
        crate::ast::lift_arrow_fns(&mut ast);
        ast
    }

    /// For every name the program spells and one it does not: the
    /// answer of the set against the walk's own. Answers how many
    /// names the walk said true for.
    fn agree(ast: &Ast) -> usize {
        let sites = Sites::of(ast, &ast.stmts);
        let mut names: Vec<&str> = vec!["__absent"];
        for e in &ast.exprs {
            match e {
                Expr::Ident(n) => names.push(n),
                Expr::Closure { captures, .. } => names.extend(captures.iter().map(String::as_str)),
                _ => {}
            }
        }
        names.sort_unstable();
        names.dedup();
        let mut hits = 0;
        for x in names {
            let q = Query {
                x,
                aliases: None,
                nest: None,
            };
            let walked = ast.stmts.iter().any(|t| stmt_writes(ast, t, &q));
            assert_eq!(sites.written(x), walked, "{x}");
            hits += walked as usize;
        }
        hits
    }

    const WRITES: &str = "let a: string[] = []; let b: string[] = []; let c: string[] = []\n\
        let d: string[] = []; let e: string[] = []; let f: string[] = []\n\
        let g: string[] = []; let h: string[] = []; let k: string[] = []\n\
        let m: string[] = []; let n: string[] = []; let o: any = null\n\
        let quiet: string[] = []; let read: string[] = []\n\
        function use(xs: string[]): number { return xs.length }\n\
        function back(): string[] { return n }\n\
        class Box { v: string[] = []; put(): void { this.v = m } }\n\
        a.push('x')\n\
        b.sort((p, q) => p.length - q.length)\n\
        use(c)\n\
        d[0] = 'y'\n\
        e = []\n\
        o = { held: f }\n\
        o = [g]\n\
        o = new Box()\n\
        h.length = 0\n\
        o = true ? k : quiet.length\n\
        quiet.sort()\n\
        for (const s of read) use([s])\n\
        if (read.length > 1) { read.join('+') }\n\
        let lx: string[] = []; let ub: any = null; let yv: string[] = []\n\
        let cap: string[] = []; let pi: number[] = []; let pm: any = null\n\
        let nw: string[] = []; let nd: string[] = []; let ax: string[] = []\n\
        let nq: any = null; let nl: any = null; let lc: any = null; let la: any = null\n\
        let lo: any = null; let lr: any = null; let sz: any = null; let sq: any = null\n\
        let ly = lx\n\
        { using ud = ub }\n\
        function* gen() { yield yv }\n\
        const cl = () => cap.length\n\
        pi[0]++\n\
        pm.n++\n\
        o = new Set(nw)\n\
        o = new ns.K(nd)\n\
        o = ax as any\n\
        o = nq ?? nl\n\
        o = lc && la\n\
        o = lo || lr\n\
        o = (sz, sq)\n";

    /// The names the lines after `read` each write or let escape once,
    /// in the order of those lines, and the argument of the `super(..)`
    /// call the test adds.
    const ONCE: [&str; 17] = [
        "lx", "ub", "yv", "cap", "pi", "pm", "nw", "nd", "ax", "nq", "nl", "lc", "la", "lo", "lr",
        "sq", "sp",
    ];

    #[test]
    fn sites_agree_with_the_window_walk() {
        // a to n and the names in `ONCE` are each written or escape
        // once; `quiet`, `read` and `sz` are only read, and the rest
        // answer whatever the walk says of them
        let mut ast = lifted(WRITES);
        // `super(..)` parses only in a constructor, which neither walk
        // enters, so the call is put at the top level by hand
        let sp = ast.add_expr(Expr::Ident("sp".to_string()));
        let sup = ast.add_expr(Expr::Super { args: vec![sp] });
        ast.stmts.push(Stmt::Expr(sup));
        assert!(agree(&ast) >= 12 + ONCE.len());
        let sites = Sites::of(&ast, &ast.stmts);
        assert!(!sites.written("quiet") && !sites.written("read") && !sites.written("sz"));
        assert!(sites.written("a") && sites.written("k") && sites.written("m"));
        for x in ONCE {
            assert!(sites.written(x), "{x}");
        }
    }

    #[test]
    fn sites_agree_where_an_arrow_is_left_unlifted() {
        let src = "let a: string[] = []\nconst f = () => a.length\n";
        let tokens = tokenize(src).expect("lex");
        let ast = parse(src, &tokens).expect("parse");
        // the walk answers true for every name once it meets an arrow
        assert_eq!(agree(&ast), 2);
        assert!(Sites::of(&ast, &ast.stmts).written("__absent"));
    }
}
