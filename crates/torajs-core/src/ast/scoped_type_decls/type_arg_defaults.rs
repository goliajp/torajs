//! A generic declaration's type-parameter defaults (`type Box<T =
//! number>`, `class C<T = string>`) stand in for the arguments a
//! reference leaves out (TS spec §3.6.1, §3.8.2): `const b: Box` is a
//! `Box<number>`, and `class D extends C {}` extends `C<string>`.
//! Every reader downstream reads the arguments off the annotation
//! spelling, so the omitted ones are written in, once, before any of
//! them runs. A default may name the parameters before it (`<K, V =
//! K[]>`); those are replaced by the arguments of the same reference.
//!
//! The scoped declaration hoist hands this every annotation together
//! with the declarations in scope at it, so a reference reads the
//! declaration it names: a class in a function body shadows an outer
//! one of its name, generic or not. A default is read where it is
//! declared, so the names in it mean what they mean there, wherever a
//! reference takes it. A reference that leaves out an argument with no
//! default is left as written.

use std::collections::HashMap;
use std::rc::Rc;

use super::super::scalar_alias_spell::{finish_spelling, inline_ann, type_word_spans, type_words};
use super::super::{Ast, Expr, ExprId, NewDefaults, Stmt, TypeParamDecl};
use super::Env;
use crate::ast::type_ann::scan::split_top_pipe;
use crate::check_type_ann_substitute::ann_substitute;

/// A default naming its own declaration (a TypeScript error) would
/// expand forever; past this depth a reference is left as written.
const MAX_DEPTH: usize = 16;

/// A declaration in scope whose list has a default: the list, its
/// defaults read in the declaration's scope, and the type parameters
/// in that scope a default names, each with its id there.
pub(super) struct Defaults {
    pub(super) params: Vec<TypeParamDecl>,
    open: Vec<(String, usize)>,
}

/// The declarations in scope by the name a reference spells; `None`
/// for one without a default, which shadows an outer one of its name.
pub(super) type InScope = HashMap<String, Option<Rc<Defaults>>>;

/// The declarations directly in `lists`, each under its source name,
/// with whether it is a `type` / `interface` (which the hoist may
/// rename). A name declared twice in one scope reads as no default.
pub(super) fn scope_decls(
    ast: &Ast,
    lists: &[&Vec<Stmt>],
) -> Vec<(String, bool, Option<Rc<Defaults>>)> {
    let mut out: Vec<(String, bool, Option<Rc<Defaults>>)> = Vec::new();
    for s in lists.iter().flat_map(|l| l.iter()) {
        let s = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_ref(),
            s => s,
        };
        let (name, is_type, d) = match s {
            Stmt::TypeDecl {
                name, type_params, ..
            } => {
                let params = (!type_params.is_empty())
                    .then(|| ast.decl_type_params.types.get(name))
                    .flatten()
                    .and_then(Option::as_ref);
                (name, true, defaults(params))
            }
            Stmt::ClassDecl { name, decl_id, .. } => {
                let params = ast.decl_type_params.classes.get(decl_id);
                (name, false, defaults(params))
            }
            _ => continue,
        };
        match out.iter_mut().find(|(n, ..)| n == name) {
            Some(seen) => seen.2 = None,
            None => out.push((name.clone(), is_type, d)),
        }
    }
    out
}

fn defaults(params: Option<&Vec<TypeParamDecl>>) -> Option<Rc<Defaults>> {
    let params = params.filter(|l| l.iter().any(|p| p.default.is_some()))?;
    let open = Vec::new();
    let params = params.clone();
    Some(Rc::new(Defaults { params, open }))
}

/// `d` with its defaults read in the scope it is declared in: the
/// nested type declarations under their hoisted names, then every
/// reference given its own omitted arguments. The declaration's own
/// parameters are no names of that scope.
pub(super) fn read_in_scope(d: &Defaults, env: &Env, scope: &InScope) -> Defaults {
    let own = |n: &String| d.params.iter().any(|p| &p.name == n);
    let mut names = env.names.clone();
    names.retain(|n, _| !own(n));
    let mut scope = scope.clone();
    scope.retain(|n, _| !own(n));
    let fill = Fill {
        scope: &scope,
        refill: true,
    };
    let params = (d.params.iter())
        .map(|p| {
            let default = p.default.as_ref().map(|ann| {
                let ann = inline_ann(ann, &names).unwrap_or_else(|| ann.clone());
                finish_spelling(fill.fill(&ann, 0))
            });
            TypeParamDecl {
                default,
                ..p.clone()
            }
        })
        .collect::<Vec<_>>();
    let named = |n: &String| {
        (params.iter()).any(|p| p.default.iter().any(|a| type_words(a).any(|w| w == n)))
    };
    let open = (env.tparams.iter())
        .filter(|(n, _)| !own(n) && named(n))
        .map(|(n, id)| (n.clone(), *id))
        .collect();
    Defaults { params, open }
}

/// `ann` with every reference to a declaration in scope given its
/// omitted arguments; `None` when nothing changes.
pub(super) fn fill_ann(scope: &InScope, ann: &str) -> Option<String> {
    let fill = Fill {
        scope,
        refill: false,
    };
    let filled = fill.fill(ann, 0);
    (filled != ann).then(|| finish_spelling(filled))
}

/// Append to `args` the defaults of the parameters it leaves out;
/// `false`, `args` untouched, when one left out has no default.
fn complete(args: &mut Vec<String>, params: &[TypeParamDecl]) -> bool {
    let fill = Fill {
        scope: &InScope::new(),
        refill: false,
    };
    fill.complete(args, params, 0)
}

/// The type arguments of a class's heritage, as written and with
/// the parent's defaults for those left out: the arguments read in
/// the class's own scope, the parent named in the enclosing one.
/// Kept under the class's `decl_id`, and under its name for the
/// readers that look a class up by name.
pub(super) fn heritage_args(
    ast: &mut Ast,
    (decl_id, class): (u32, &str),
    parent: ExprId,
    (outer, env): (&Env, &Env),
) {
    let parent = ast.parent_ident_name(Some(parent)).map(str::to_string);
    let heritage = &ast.decl_type_params.heritage;
    let mut args = heritage.get(&decl_id).cloned().unwrap_or_default();
    for a in args.iter_mut() {
        env.sub(a);
    }
    if let Some(Some(d)) = parent.and_then(|p| outer.defaults.get(&p)) {
        complete(&mut args, &d.params);
    }
    if !args.is_empty() {
        ast.decl_type_params.heritage.insert(decl_id, args.clone());
        ast.class_parent_type_args.insert(class.to_string(), args);
    }
}

/// A `new` of a class in scope whose list has defaults, recorded with
/// the type parameters of the class's scope that are the same ones
/// here. Some type arguments written: the rest are their defaults.
/// None written: the call inference reads the constructor's arguments
/// and the contextual type first and takes a default only for a
/// parameter neither binds (TS spec §4.15.2).
pub(super) fn new_args(ast: &mut Ast, eid: ExprId, env: &Env) {
    let Expr::New {
        class_name,
        type_args,
        ..
    } = &mut ast.exprs[eid.0 as usize]
    else {
        return;
    };
    let Some(Some(d)) = env.defaults.get(class_name.as_str()) else {
        return;
    };
    let written = type_args.len();
    if written > 0 {
        complete(type_args, &d.params);
    }
    let new = NewDefaults {
        params: d.params.iter().map(|p| p.name.clone()).collect(),
        defaults: d.params.iter().map(|p| p.default.clone()).collect(),
        written,
        open: (d.open.iter())
            .filter(|(n, id)| env.tparams.get(n) == Some(id))
            .map(|(n, _)| n.clone())
            .collect(),
    };
    ast.decl_type_params.news.insert(eid, new);
}

struct Fill<'a> {
    scope: &'a InScope,
    /// whether a default written in is filled again: only while it is
    /// read in its own scope, as everywhere else it already has been
    refill: bool,
}

impl Fill<'_> {
    /// `ann` with every reference to a declaration in scope given its
    /// omitted arguments, inner references first.
    fn fill(&self, ann: &str, depth: usize) -> String {
        let mut out = String::with_capacity(ann.len());
        let mut copied = 0usize;
        for (start, end) in type_word_spans(ann) {
            if start < copied {
                continue;
            }
            let Some(Some(d)) = self.scope.get(&ann[start..end]) else {
                continue;
            };
            let (mut args, past) = match ann.as_bytes().get(end) {
                Some(b'<') => {
                    let close = matching_angle(ann, end + 1);
                    let inner = &ann[end + 1..close];
                    let args = (split_top_pipe(inner).into_iter())
                        .map(|a| self.fill(a, depth))
                        .collect();
                    (args, (close + 1).min(ann.len()))
                }
                _ => (Vec::new(), end),
            };
            if !self.complete(&mut args, &d.params, depth) && past == end {
                continue;
            }
            out.push_str(&ann[copied..end]);
            out.push('<');
            out.push_str(&args.join("|"));
            out.push('>');
            copied = past;
        }
        out.push_str(&ann[copied..]);
        out
    }

    /// Append the defaults of the parameters `args` leaves out, each
    /// with the parameters before it replaced by their arguments.
    /// `false`, `args` untouched, when one left out has no default.
    fn complete(&self, args: &mut Vec<String>, params: &[TypeParamDecl], depth: usize) -> bool {
        if args.len() >= params.len() {
            return true;
        }
        let defaults: Option<Vec<&str>> = (params[args.len()..].iter())
            .map(|p| p.default.as_deref())
            .collect();
        let Some(defaults) = defaults.filter(|_| depth < MAX_DEPTH) else {
            return false;
        };
        for default in defaults {
            let subst: Vec<(String, String)> = (params.iter())
                .map(|p| p.name.clone())
                .zip(args.iter().cloned())
                .collect();
            let default = ann_substitute(default, &subst);
            args.push(match self.refill {
                true => self.fill(&default, depth + 1),
                false => default,
            });
        }
        true
    }
}

/// The index of the `>` closing the argument list whose contents start
/// at `open`; a function type's `->` is not a close.
fn matching_angle(s: &str, open: usize) -> usize {
    let mut depth = 1usize;
    let mut prev = 0u8;
    for (i, c) in s.bytes().enumerate().skip(open) {
        match c {
            b'<' => depth += 1,
            b'>' if prev != b'-' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        prev = c;
    }
    s.len()
}

#[cfg(test)]
mod tests;
