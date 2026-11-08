//! Whether a program that reaches a class only through the `util`
//! module's hidden binding can observe it. The module's body runs on
//! any import, so its holder (`const __util_TextEncoder =
//! __TextEncoder`) and its default export object always land; a
//! program that reads neither the class nor those objects in a way
//! that could reach it gets an `undefined` binding instead of the
//! class, and pays nothing for it.
//!
//! The answer follows where the class flows and is conservative: a
//! value that holds the class, or an object with a field that leads to
//! it, may only
//! - initialize a top-level declaration, whose reads are followed in
//!   turn;
//! - be a field of an object literal that initializes a top-level
//!   declaration, which then leads to it through that field, when every
//!   field of that literal is a plain data field (no spread, computed
//!   key, `__proto__`, accessor or function value, any of which can
//!   hand the value out under another name);
//! - for an object, be read for a member, which is followed when the
//!   member is a field that leads to the class.
//!
//! Every other use, and any spelling of the class's name as a member
//! name or a string, counts as observing it. A node no statement or
//! side table reaches is no use.

use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, Expr, ExprId, PropKey, Stmt};

/// What a value is, as far as reaching the class goes.
#[derive(Clone, Copy)]
enum Val<'a> {
    /// The class itself.
    Class,
    /// The object the top-level declaration of this name initializes.
    Obj(&'a str),
}

struct Flow<'a> {
    decl_of_init: HashMap<ExprId, &'a str>,
    member_of: HashMap<ExprId, (ExprId, &'a str)>,
    field_of: HashMap<ExprId, (ExprId, &'a PropKey)>,
    /// Object literals with a field that is not plain data.
    opaque: HashSet<ExprId>,
    /// The fields of each object that lead to the class.
    leads: HashMap<&'a str, Vec<(&'a PropKey, Val<'a>)>>,
    work: Vec<(&'a str, Val<'a>)>,
}

/// Some use of the class held by `hidden` could observe it.
pub(super) fn observed<'a>(ast: &'a Ast, hidden: &'a str, name: &str) -> bool {
    let mut flow = Flow {
        decl_of_init: HashMap::new(),
        member_of: HashMap::new(),
        field_of: HashMap::new(),
        opaque: HashSet::new(),
        leads: HashMap::new(),
        work: Vec::new(),
    };
    for s in &ast.stmts {
        if let Stmt::LetDecl { name, init, .. } = s {
            flow.decl_of_init.insert(*init, name);
        }
    }
    // a rewrite can leave a node no statement reaches any more, which
    // is no use of anything
    let live = crate::modules::dead_lib_exprs::live_exprs(ast);
    for (i, e) in ast.exprs.iter().enumerate() {
        let id = ExprId(i as u32);
        match e {
            Expr::Member { name: n, .. } | Expr::OptChain { name: n, .. } if n == name => {
                return true;
            }
            Expr::String(s) if s.as_str() == Some(name) => return true,
            _ if !live[i] => {}
            Expr::Member { obj, name: n } => {
                flow.member_of.insert(*obj, (id, n));
            }
            Expr::ObjectLit { fields } => {
                flow.field_of
                    .extend(fields.iter().map(|(k, v)| (*v, (id, k))));
                if fields.iter().any(|(k, v)| !plain_field(ast, k, *v)) {
                    flow.opaque.insert(id);
                }
            }
            _ => {}
        }
    }
    // a binding is scanned again only when its object gained a lead
    let mut scanned: HashMap<&str, usize> = HashMap::new();
    let mut bindings = vec![(hidden, Val::Class)];
    loop {
        bindings.append(&mut flow.work);
        let Some((b, v)) = bindings.pop() else {
            return false;
        };
        let leads = match v {
            Val::Obj(o) => flow.leads.get(o).map_or(0, Vec::len),
            Val::Class => 0,
        };
        if scanned.insert(b, leads) == Some(leads) {
            continue;
        }
        for (i, e) in ast.exprs.iter().enumerate() {
            let reaches = live[i]
                && match e {
                    Expr::Ident(n) if n == b => !flow.follow(ExprId(i as u32), v),
                    Expr::New { class_name, .. } => class_name == b,
                    _ => false,
                };
            if reaches {
                return true;
            }
        }
    }
}

impl<'a> Flow<'a> {
    /// Follows the value `v` at `id`; false when this use may observe
    /// the class.
    fn follow(&mut self, id: ExprId, v: Val<'a>) -> bool {
        if let Some(&alias) = self.decl_of_init.get(&id) {
            self.work.push((alias, v));
            return true;
        }
        if let Some(&(member, field)) = self.member_of.get(&id) {
            let Val::Obj(o) = v else {
                return false;
            };
            let led: Vec<Val<'a>> = (self.leads.get(o).into_iter().flatten())
                .filter(|(k, _)| **k == field)
                .map(|(_, inner)| *inner)
                .collect();
            return led.into_iter().all(|inner| self.follow(member, inner));
        }
        if let Some(&(lit, key)) = self.field_of.get(&id)
            && !self.opaque.contains(&lit)
            && let Some(&o) = self.decl_of_init.get(&lit)
        {
            self.leads.entry(o).or_default().push((key, v));
            self.work.push((o, Val::Obj(o)));
            return true;
        }
        false
    }
}

/// A field that only a member read of its own key gets back: not a
/// parser sentinel key (spread, computed key, accessor), not
/// `__proto__`, and not a function, which can read the other fields
/// through `this`.
fn plain_field(ast: &Ast, key: &PropKey, value: ExprId) -> bool {
    const SENTINELS: [&str; 5] = [
        "__spread__",
        "__computed_",
        "__proto__",
        "__getter_",
        "__setter_",
    ];
    !SENTINELS.iter().any(|p| key.starts_with(p))
        && !matches!(
            ast.get_expr(value),
            Expr::ArrowFn { .. } | Expr::Closure { .. }
        )
}

#[cfg(test)]
mod tests {
    use super::observed;
    use crate::ast::Ast;
    use crate::{lexer, parser};

    fn obs(src: &str) -> bool {
        let tokens = lexer::tokenize(src).expect("lexes");
        let ast: Ast = parser::parse(src, &tokens).expect("parses");
        observed(&ast, "__TextEncoder", "TextEncoder")
    }

    /// the `util` module's own statements, as they land
    const MODULE: &str = "const __util_TextEncoder = __TextEncoder;\n\
                          const __util = { TextEncoder: __util_TextEncoder, f: 1 };\n";

    #[test]
    fn reads_of_other_members_do_not_observe() {
        assert!(!obs(MODULE));
        for user in [
            "const util = __util;\nconsole.log(util.f);\n",
            // a namespace object, its default field the default export
            "const d = __util;\nconst ns = { default: d, TextEncoder: __util_TextEncoder };\n\
             console.log(ns.default.f);\n",
        ] {
            assert!(!obs(&format!("{MODULE}{user}")), "{user}");
        }
    }

    #[test]
    fn a_reach_of_the_class_observes() {
        for user in [
            "const util = __util;\nconsole.log(util.TextEncoder);\n",
            "const util = __util;\nconsole.log(util[\"TextEncoder\"]);\n",
            "const util = __util;\nconsole.log(Object.keys(util));\n",
            "const util = __util;\nconst k = \"Text\" + \"Encoder\";\nconsole.log(util[k]);\n",
            "const TE = __TextEncoder;\nnew TE();\n",
            "const TE = __TextEncoder;\nclass S extends TE {}\n",
            "function f() { return __util; }\nf();\n",
            "const ns = { default: __util };\nconst d = ns.default;\nconsole.log(d);\n",
        ] {
            assert!(obs(&format!("{MODULE}{user}")), "{user}");
        }
    }

    #[test]
    fn a_literal_with_a_field_that_is_not_plain_data_observes() {
        // each hands the util object out under a member name other than
        // the field that holds it
        for user in [
            "const ns = { u: __util };\nconst o = { ...ns };\nconst d = o.u;\n",
            "const k = \"u\";\nconst o = { [k]: __util };\nconst d = o.u;\n",
            "const ns = { u: __util };\nconst o = { __proto__: ns };\nconst d = o.u;\n",
            "const o = { u0: __util, get u() { return this.u0; } };\nconst d = o.u;\n",
            "const o = { u0: __util, set u(v) {} };\nconst d = o.u0;\n",
            "const o = { u0: __util, m() { return this.u0; } };\nconst d = o.m();\n",
            "const o = { u0: __util, m: () => 1 };\nconst d = o.f;\n",
        ] {
            assert!(obs(&format!("{MODULE}{user}")), "{user}");
        }
    }
}
