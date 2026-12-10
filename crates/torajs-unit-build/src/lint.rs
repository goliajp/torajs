//! What a module must hold to compile as a unit, checked before and
//! after it is lowered. A program that links the unit reaches it only
//! through its exports, so the faces they show must not depend on the
//! program: every parameter, return and public field of an export is
//! typed in the source, no export is entered as a generator or an
//! async function, the top level does not await (the init the program
//! calls is an ordinary function), a default value is a literal (it is
//! padded into the program's own call sites), and an exported `const`
//! is a data global the program can read.

use torajs_core::ast::unit_marks::{async_method, generator_method_fn, top_level_awaits};
use torajs_core::ast::{
    Ast, ClassMethod, Expr, ExprId, Param, PropKey, StaticInit, Stmt, UnaryOp, Visibility,
};
use torajs_core::ssa::Module;

use crate::surface::{Exported, Place, Surface};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// A parameter, return or public field of an export has no type.
    Unannotated,
    /// An export is a generator.
    Generator,
    /// An export is async.
    Async,
    /// The module's top level awaits.
    TopLevelAwait,
    /// A default value of an export's parameter is no literal.
    Default,
    /// An exported `const` lowered to no data global.
    ConstNotData,
    /// A face of an exported class names one of its type parameters.
    TypeParamInFace,
    /// The source declares a member `then` or spells the string.
    ThenInSource,
}

/// One breach of a rule: the rule, what breaks it (`f(x)` a parameter,
/// `f:return` a return, `C.m` a member, `C.constructor(x)`) and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub rule: Rule,
    pub name: String,
    pub at: Option<Place>,
}

/// The breaches the built-in sources hold today, each a module, a rule,
/// a name and the file that holds it. The lint reports them and lets
/// the unit compile; a breach outside the list stops it.
pub const KNOWN: &[(&str, Rule, &str, &str)] = &[
    (
        STREAM,
        Rule::Unannotated,
        "Stream.Readable:return",
        READABLE,
    ),
    (
        STREAM,
        Rule::Unannotated,
        "Stream.Writable:return",
        READABLE,
    ),
    (STREAM, Rule::Unannotated, "Stream.Duplex:return", READABLE),
    (
        STREAM,
        Rule::Unannotated,
        "Stream.Transform:return",
        READABLE,
    ),
    (
        STREAM,
        Rule::Unannotated,
        "Stream.PassThrough:return",
        READABLE,
    ),
    (STREAM, Rule::Unannotated, "Stream.Stream:return", READABLE),
    // `[Symbol.asyncIterator]()`, under the name the parser gives it
    (
        STREAM,
        Rule::Unannotated,
        "Readable.__ccm_0__:return",
        READABLE,
    ),
    (HTTP, Rule::ConstNotData, "METHODS", "node_http.rs"),
    (HTTP, Rule::ConstNotData, "maxHeaderSize", "node_http.rs"),
    (HTTP, Rule::ConstNotData, "__http", "node_http_client.rs"),
];

const STREAM: &str = "stream";
const HTTP: &str = "http";
const READABLE: &str = "node_stream_readable.rs";

/// Whether `v`, found in `module`, is on [`KNOWN`].
pub fn is_known(module: &str, v: &Violation) -> bool {
    KNOWN
        .iter()
        .any(|&(m, rule, name, _)| m == module && rule == v.rule && name == v.name)
}

/// The breaches the source shows.
pub fn source(s: &Surface) -> Vec<Violation> {
    let mut out = Out { s, v: Vec::new() };
    if top_level_awaits(&s.ast) {
        out.push(Rule::TopLevelAwait, String::new(), None);
    }
    for e in &s.exports {
        match e {
            Exported::Function(f) => out.function(f),
            Exported::Class(c) => out.class(c),
            Exported::Const(_) => {}
        }
    }
    // an exported class's ancestors declared here are entries too
    for c in crate::surface::unexported_ancestors(s) {
        out.class(c);
    }
    out.face_types();
    out.then_free();
    out.v
}

/// The breaches only the lowered module shows.
pub fn module(s: &Surface, module: &Module) -> Vec<Violation> {
    let data = |n: &str| module.data_globals.iter().any(|g| g.name == n);
    (s.exports.iter())
        .filter_map(|e| match e {
            Exported::Const(n) if !data(n) => Some(Violation {
                rule: Rule::ConstNotData,
                name: n.clone(),
                at: None,
            }),
            _ => None,
        })
        .collect()
}

struct Out<'a> {
    s: &'a Surface,
    v: Vec<Violation>,
}

impl Out<'_> {
    fn push(&mut self, rule: Rule, name: String, at: Option<usize>) {
        let at = at.map(|b| self.s.place(b));
        self.v.push(Violation { rule, name, at });
    }

    fn function(&mut self, f: &Stmt) {
        let Stmt::FnDecl {
            name,
            params,
            return_type,
            is_generator,
            span,
            ..
        } = f
        else {
            return;
        };
        let s = self.s;
        let ast = &s.ast;
        let at = Some(span.start as usize);
        if *is_generator || ast.async_generator_fns.contains(name) {
            self.push(Rule::Generator, name.clone(), at);
        }
        if ast.async_fns.contains(name) {
            self.push(Rule::Async, name.clone(), at);
        }
        self.params(name, params, at);
        if return_type.is_none() {
            self.push(Rule::Unannotated, format!("{name}:return"), at);
        }
    }

    fn params(&mut self, owner: &str, params: &[Param], at: Option<usize>) {
        for p in params {
            let name = format!("{owner}({})", p.name);
            if p.type_ann.is_none() {
                self.push(Rule::Unannotated, name.clone(), at);
            }
            if p.default.is_some_and(|d| !literal(&self.s.ast, d)) {
                self.push(Rule::Default, name, at);
            }
        }
    }

    fn class(&mut self, c: &Stmt) {
        let Stmt::ClassDecl {
            name,
            decl_id,
            fields,
            static_init,
            ctor,
            methods,
            static_methods,
            ..
        } = c
        else {
            return;
        };
        let at = self.s.class_at(name);
        if let Some(ctor) = ctor {
            self.params(&format!("{name}.constructor"), &ctor.params, at);
        }
        let statics = static_methods.iter().map(|m| (true, m));
        for (is_static, m) in methods.iter().map(|m| (false, m)).chain(statics) {
            if !self.private(name, &m.name) {
                self.method(name, *decl_id, is_static, m);
            }
        }
        let static_fields = static_init.iter().filter_map(|i| match i {
            StaticInit::Field(f) => Some(&f.name),
            _ => None,
        });
        for f in fields.iter().map(|(f, _)| f).chain(static_fields) {
            let key = (name.clone(), f.clone());
            let bare = self.s.ast.field_modifiers.unannotated.contains(&key);
            if bare && !self.private(name, f) {
                self.push(Rule::Unannotated, format!("{name}.{}", f.lossy()), at);
            }
        }
    }

    fn private(&self, class: &str, member: &PropKey) -> bool {
        let key = (class.to_string(), member.clone());
        self.s.ast.member_visibility.get(&key) == Some(&Visibility::Private)
    }

    fn method(&mut self, class: &str, decl_id: u32, is_static: bool, m: &ClassMethod) {
        let s = self.s;
        let ast = &s.ast;
        let member = m.name.lossy();
        let name = format!("{class}.{member}");
        let at = Some(m.span.start as usize).filter(|&b| b != 0);
        let hoisted = generator_method_fn(class, &member);
        let generator = top_level_fns(ast).any(|(n, g)| g && n == hoisted);
        if generator {
            self.push(Rule::Generator, name.clone(), at);
        }
        if async_method(ast, decl_id, is_static, &m.name) {
            self.push(Rule::Async, name.clone(), at);
        }
        self.params(&name, &m.params, at);
        let setter = m.accessor_kind == Some(torajs_core::ast::AccessorKind::Setter);
        // a generator method's class keeps a forwarder whose return the
        // parser leaves unwritten; the method is refused already
        if m.return_type.is_none() && !setter && !generator {
            self.push(Rule::Unannotated, format!("{name}:return"), at);
        }
    }
}

/// Every top-level function: its name and whether it is a generator.
fn top_level_fns(ast: &Ast) -> impl Iterator<Item = (&str, bool)> {
    ast.stmts.iter().filter_map(|s| match s {
        Stmt::FnDecl {
            name, is_generator, ..
        } => Some((name.as_str(), *is_generator)),
        _ => None,
    })
}

/// Whether `e` is a literal: a number (negated or not), a string, a
/// boolean, `null` or `undefined`.
fn literal(ast: &Ast, e: ExprId) -> bool {
    match ast.get_expr(e) {
        Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Null => true,
        Expr::Ident(n) => n == "undefined",
        Expr::UndefSlot(_) => true,
        Expr::Unary {
            op: UnaryOp::Neg,
            expr,
        } => matches!(ast.get_expr(*expr), Expr::Number(_)),
        _ => false,
    }
}

mod face_types;
pub use face_types::single_instance;

#[cfg(test)]
mod tests;
