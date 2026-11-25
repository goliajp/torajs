//! What a receiver whose static type is a class says about one of its
//! methods: the parameters an arrow handed to it takes, and what a call
//! of it returns. The method is the one an instance of the class runs:
//! the class's own (`__cm_<C>__<m>`) or the nearest ancestor's, read
//! through the class's type arguments when the class is generic; one a
//! descendant may replace with another face is not answered, since the
//! value may run that one.

use super::super::infer_closure_typevars::mentions_any_word;
use super::super::type_ann::{kw, scan::split_top_pipe, subst::substitute_in_ann};
use super::super::{Ast, Expr, ExprId, PropKey, Stmt, mangle_key};
use super::{AnnScopes, resolve_receiver_ann};

/// A class type: its name and its type parameters bound to the
/// arguments the annotation gives them.
pub(in crate::ast) struct ClassType<'a> {
    pub name: &'a str,
    subst: Vec<(String, String)>,
}

/// `C` or `C<args>` naming a class the program has. A generic class
/// written without its arguments, or with a number of them that the
/// flat spelling cannot tell apart, is no type this can read.
pub(in crate::ast) fn class_type<'a>(ast: &Ast, ann: &'a str) -> Option<ClassType<'a>> {
    let ann = ann.trim();
    let (name, args) = match ann.split_once('<') {
        Some((n, rest)) => (n, Some(rest.strip_suffix('>')?)),
        None => (ann, None),
    };
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$' || c == '%')
        || !ast.class_parents.contains_key(name)
    {
        return None;
    }
    let tps = ast
        .class_type_params
        .get(name)
        .map_or(&[][..], Vec::as_slice);
    let args = match (args, tps.len()) {
        // the class read from inside, or written bare: its parameters
        // stand for themselves
        (None, _) => tps.iter().map(String::as_str).collect(),
        (Some(a), 1) => vec![a],
        (Some(a), n) if n > 1 => split_top_pipe(a),
        _ => return None,
    };
    if args.len() != tps.len() {
        return None;
    }
    let subst = (tps.iter().cloned())
        .zip(args.iter().map(|a| a.trim().to_string()))
        .collect();
    Some(ClassType { name, subst })
}

/// The method `method` a class instance runs, as a function the desugar
/// lifted: the class's own, or the one the nearest ancestor declares.
/// Its user parameters and return, with the class's type parameters
/// replaced by the arguments, and the type parameters the method
/// declares itself. A getter of that name answers the call with
/// whatever it returns, so it has none; one inherited from a generic
/// class would need that class's arguments, which the flat spelling of
/// the subclass does not carry.
pub(in crate::ast) struct ClassMethod {
    pub fn_name: String,
    pub params: Vec<Option<String>>,
    pub ret: Option<String>,
    pub own_tps: Vec<String>,
}

pub(in crate::ast) fn class_method(ast: &Ast, ann: &str, method: &str) -> Option<ClassMethod> {
    let class = class_type(ast, ann)?;
    let owner = declarer(ast, class.name, method)?;
    let subst = if owner == class.name {
        class.subst
    } else if (ast.class_type_params.get(owner)).is_some_and(|t| !t.is_empty()) {
        return None;
    } else {
        Vec::new()
    };
    let name = cm_name(owner, method);
    let getter = fn_decl(ast, &format!("{name}_get")).is_some();
    if getter || overridden(ast, class.name, owner, method) {
        return None;
    }
    let Stmt::FnDecl {
        params,
        type_params,
        return_type,
        ..
    } = fn_decl(ast, &name)?
    else {
        return None;
    };
    let sub = |a: &String| substitute_in_ann(a, &subst);
    // a class parameter bound to a spelling that still names one is as
    // open at the call as the method's own
    let open = |t: &String| match subst.iter().find(|(c, _)| c == t) {
        Some((_, arg)) => mentions_any_word(arg, type_params),
        None => true,
    };
    let own_tps = type_params.iter().filter(|t| open(t)).cloned().collect();
    Some(ClassMethod {
        fn_name: name.clone(),
        params: user_params(params)
            .map(|p| p.type_ann.as_ref().map(sub))
            .collect(),
        ret: return_type.as_ref().map(sub),
        own_tps,
    })
}

/// The lifted function of the `method` a class instance runs, when the
/// class is not generic (its declaration then names no type argument
/// the call would have to supply).
pub(in crate::ast) fn own_method_fn(ast: &Ast, ann: &str, method: &str) -> Option<String> {
    if !class_type(ast, ann)?.subst.is_empty() {
        return None;
    }
    Some(class_method(ast, ann, method)?.fn_name)
}

/// What a call of the class's own `method` returns, as its declaration
/// writes it, when that names no type parameter of the method's own.
pub(in crate::ast) fn class_method_ret(ast: &Ast, ann: &str, method: &str) -> Option<String> {
    let m = class_method(ast, ann, method)?;
    let ret = m.ret?;
    let words = mentions_any_word(&ret, &m.own_tps);
    (!words && !kw::is_any_or_unknown(&ret)).then_some(ret)
}

/// A call `f(..)` of the program's non-generic function `f` whose
/// return type is written as a class (the factory `new C(..)` has
/// become by now among them), unless a binding the site sees shadows
/// the function.
pub(in crate::ast) fn fn_class_ret(ast: &Ast, f: &str, shadowed: bool) -> Option<String> {
    if shadowed {
        return None;
    }
    let Stmt::FnDecl {
        type_params,
        return_type,
        ..
    } = fn_decl(ast, f)?
    else {
        return None;
    };
    let ret = return_type.as_deref()?;
    (type_params.is_empty() && class_type(ast, ret).is_some()).then(|| ret.to_string())
}

fn cm_name(class: &str, method: &str) -> String {
    let key = PropKey::from(method);
    format!("__cm_{class}__{}", mangle_key(key.as_wtf8()))
}

fn fn_decl<'a>(ast: &'a Ast, name: &str) -> Option<&'a Stmt> {
    (ast.stmts.iter()).find(|s| matches!(s, Stmt::FnDecl { name: n, .. } if n == name))
}

fn user_params(params: &[super::super::Param]) -> impl Iterator<Item = &super::super::Param> {
    (params.iter()).filter(|p| p.name != "__env" && p.name != "__this")
}

/// The class itself or its nearest ancestor that declares `method` (a
/// method or an accessor).
fn declarer<'a>(ast: &'a Ast, class: &'a str, method: &str) -> Option<&'a str> {
    let mut c = class;
    loop {
        let own = cm_name(c, method);
        if ["", "_get", "_set"]
            .iter()
            .any(|k| fn_decl(ast, &format!("{own}{k}")).is_some())
        {
            return Some(c);
        }
        c = ast.class_parents.get(c)?.as_deref()?;
    }
}

/// Does a class descending from `class` give `method` another face than
/// `owner`'s: an accessor of that name, or a method whose parameters,
/// return or type parameters are written differently? One written the
/// same way calls an arrow handed to it the same way, whichever runs.
fn overridden(ast: &Ast, class: &str, owner: &str, method: &str) -> bool {
    let own = fn_decl(ast, &cm_name(owner, method));
    let face = |s: &Stmt| match s {
        Stmt::FnDecl {
            params,
            type_params,
            return_type,
            ..
        } => Some((
            user_params(params)
                .map(|p| p.type_ann.clone())
                .collect::<Vec<_>>(),
            type_params.clone(),
            return_type.clone(),
        )),
        _ => None,
    };
    let own_face = own.and_then(face);
    ast.class_parents.keys().any(|c| {
        if c == class || !descends(ast, c, class) {
            return false;
        }
        let sub = cm_name(c, method);
        let accessor = |k: &str| fn_decl(ast, &format!("{sub}{k}")).is_some();
        if accessor("_get") || accessor("_set") {
            return true;
        }
        match fn_decl(ast, &sub) {
            None => false,
            Some(s) => own_face.is_none() || face(s) != own_face,
        }
    })
}

/// Is `class` a proper ancestor of `c`?
fn descends<'a>(ast: &'a Ast, mut c: &'a str, class: &str) -> bool {
    while let Some(Some(p)) = ast.class_parents.get(c) {
        if p == class {
            return true;
        }
        c = p;
    }
    false
}

/// Does the program assign to a property named `method` (`o.m = …`,
/// `o["m"] = …`) on an object that may be an instance of `class`: one
/// whose type, read where the assignment is, is a class of the same
/// line (the class, an ancestor that may hold one, a descendant that
/// is one), or cannot be read. An object of another class, or of a
/// structural or primitive type, holds no instance of it.
pub(in crate::ast) fn written_on_class(
    ast: &Ast,
    scopes: &AnnScopes,
    class: &str,
    method: &str,
) -> bool {
    ast.exprs.iter().enumerate().any(|(i, e)| {
        let Expr::Assign { target, .. } = e else {
            return false;
        };
        let obj = match ast.get_expr(*target) {
            Expr::Member { obj, name } if name == method => *obj,
            Expr::Index { obj, index }
                if matches!(ast.get_expr(*index), Expr::String(s) if s.as_str() == Some(method)) =>
            {
                *obj
            }
            _ => return false,
        };
        let site = ExprId(i as u32);
        let Some(ann) = resolve_receiver_ann(ast, obj, scopes.at(ast, site), None) else {
            return true;
        };
        if kw::is_any_or_unknown(&ann) || ann.trim() == "object" {
            return true;
        }
        class_type(ast, &ann).is_some_and(|t| {
            t.name == class || descends(ast, t.name, class) || descends(ast, class, t.name)
        })
    })
}
