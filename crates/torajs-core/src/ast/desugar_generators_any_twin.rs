//! The all-`any` twin of a generator whose parameters a value of
//! another kind can reach.
//!
//! `function* gen(s: string) { yield s.length }` desugars to a factory
//! `gen(s)` that stores `s` in a `string` field of `__Gen%gen`, and the
//! machine reads `this.s.length` at that field's layout. Reached
//! through `any` (`const g: any = gen; g(5)`) or called with an `any`
//! argument, the call must bind the value as passed (§10.2.1.3) and
//! read `s.length` as a [[Get]] on it (§13.3.2.1): `undefined` for
//! `5`. A plain function takes an all-`any` clone of its body for
//! that (`check_monomorph_any_widen`), but a generator's body is no
//! longer a body by then: it is a class whose field types the clone
//! cannot change. So the twin is cut here, from the source generator,
//! before the machine is built: `function* __genany_<name>` with
//! every parameter `any` (a rest `any[]`) and the yield type `any`. It
//! desugars like any generator, into its own `__Gen%__genany_<name>`
//! whose param fields are `any`; the typed generator is untouched and
//! still serves every argument that fits. The widen lanes call the
//! twin instead of cloning the factory ([`generator_any_twin`]).
//!
//! Minted only for a generator with a parameter that does not travel
//! as `any`, by the verdict every function reached through `any` is
//! twinned by (`declares_lossy_slot`), whose factory may meet such an
//! argument: its name is read as
//! a value (the callee of a direct call does not count), its
//! capturing expression's wrapper is, or the checker found a direct
//! call handing it an `any` argument and asked for the twin
//! ([`Ast::recompile_requests`]; the driver compiles again). A
//! generator nothing reaches that way carries no twin. A generator
//! expression that reads an enclosing local by
//! reference shares its wrapper's capture record with the twin: the
//! wrapper's twin calls it with the original's env. Left out: the
//! frame link (`desugar_generators_frame_link`) — a by-reference
//! wrapper inside another generator's body, and that generator —
//! which edits the nested factory and its record by name.

use super::clone_body::BodyCloner;
use crate::ast::type_ann::kw;
use std::collections::HashSet;

use super::desugar_names::GEN_CLASS;
use super::{Ast, Expr, ExprId, Param, Stmt};
use crate::check_monomorph_any_widen::struct_escape::declares_lossy_slot;

const PREFIX: &str = "__genany_";

/// The twin factory of generator factory `name`, when one was minted.
/// A generator factory without one is asked for one on `ast`: the
/// driver compiles the program again with the request seeded.
pub(crate) fn generator_any_twin(ast: &mut Ast, name: &str) -> Option<String> {
    let twin = format!("{PREFIX}{name}");
    if ast.generator_factory_classes.contains_key(&twin) {
        return Some(twin);
    }
    if ast.generator_factory_classes.contains_key(name) && !name.starts_with(PREFIX) {
        ast.recompile_requests.insert(name.to_string());
    }
    None
}

/// Is `name` a decl the twin of some generator desugared into: the
/// factory, its iterator class's ctor, methods and step type, or the
/// class's own factory?
pub(crate) fn is_generator_any_twin_decl(name: &str) -> bool {
    const GEN: &[u8] = GEN_CLASS.as_bytes();
    name.starts_with(PREFIX)
        || (name.as_bytes().windows(GEN.len() + PREFIX.len()))
            .any(|w| w.starts_with(GEN) && w.ends_with(PREFIX.as_bytes()))
}

/// The twin factory of `name`, when one was minted (no request).
pub(crate) fn minted_generator_any_twin(ast: &Ast, name: &str) -> Option<String> {
    let twin = format!("{PREFIX}{name}");
    ast.generator_factory_classes
        .contains_key(&twin)
        .then_some(twin)
}

/// Whether a generator factory's twin was asked for and not minted: a
/// generator holding a by-reference wrapper, or one such a wrapper
/// links, has none. An `any` argument into its typed slot then keeps
/// the caller-side coerce, since the factory itself is no body to clone.
pub(crate) fn generator_any_twin_barred(ast: &Ast, name: &str) -> bool {
    ast.generator_factory_classes.contains_key(name)
        && ast.recompile_requests.contains(name)
        && minted_generator_any_twin(ast, name).is_none()
}

/// The request that types field `field` of iterator class `class` as
/// the twin's iterator class: a local of one generator holding what a
/// call retargeted to another generator's twin answers
/// (`const it = g(anyv)`, the delegate of `yield* g(anyv)`). Its
/// declared class is the original's, `__Gen%<g>`, which the twin's
/// instance does not fit; the checker asks, the driver compiles again.
pub(crate) fn twin_field_request(class: &str, field: &str) -> String {
    format!("{class}.{field}")
}

/// The request that types that field `any`: it is stored both the
/// twin's instance and an instance of the original's class not made by
/// a direct call (`it = h(anyv); …; it = other`). The two classes are
/// siblings, so only an `any` field holds either.
pub(crate) fn either_field_request(class: &str, field: &str) -> String {
    format!("{class}.{field}:any")
}

/// The twin's iterator class of the generator whose iterator class is
/// `class`.
pub(crate) fn twin_iter_class(class: &str) -> Option<String> {
    let g = class.strip_prefix(GEN_CLASS)?;
    (!g.starts_with(PREFIX)).then(|| format!("{GEN_CLASS}{PREFIX}{g}"))
}

/// Whether iterator classes `a` and `b` are a generator's and its
/// twin's, either way round: siblings, neither admits the other.
pub(crate) fn twin_classes(a: &str, b: &str) -> bool {
    twin_iter_class(a).as_deref() == Some(b) || twin_iter_class(b).as_deref() == Some(a)
}

/// The requests that type the sniffed return of function `name` as
/// the twin's iterator class (it returns what a call retargeted to the
/// twin answers, `function mk() { return g(anyv) }`), and as `any` (it
/// also returns an instance of the original's class no direct call
/// made), the way [`twin_field_request`] / [`either_field_request`]
/// type a generator's local.
pub(crate) fn twin_ret_request(name: &str) -> String {
    format!("{name}()")
}

pub(crate) fn either_ret_request(name: &str) -> String {
    format!("{name}():any")
}

/// The request that types parameter `index` of function `name`,
/// left unannotated, `any` instead of a type parameter: an array it
/// receives is stored a generator's twin iterator into an element
/// typed by the original's class (`a[0] = c ? g(1) : g(anyv)`). The
/// array then reaches the body as `any`, whose element stores keep
/// the value as it is.
pub(crate) fn twin_param_request(name: &str, index: usize) -> String {
    format!("{name}({index}):any")
}

/// The sniffed return annotation `ann` of function `name` as the
/// checker asked for it, when it did.
pub(crate) fn twin_ret_ann(
    requests: &std::collections::HashSet<String>,
    name: &str,
    ann: &str,
) -> Option<String> {
    if requests.contains(&either_ret_request(name)) {
        return Some(kw::any());
    }
    if !requests.contains(&twin_ret_request(name)) {
        return None;
    }
    twin_iter_class(ann)
}

/// The sniffed returns the checker asked about, of whichever function
/// the sniff typed: a class method (`make() { return g(anyv) }`), a
/// lifted closure or arrow. `unwritten` names the functions whose
/// return the program left out; a written one keeps its type whatever
/// was asked. One already retyped stays as it is.
pub(crate) fn apply_twin_ret_requests(
    stmts: &mut [Stmt],
    requests: &HashSet<String>,
    unwritten: &HashSet<String>,
) {
    if requests.is_empty() {
        return;
    }
    for s in stmts {
        if let Stmt::FnDecl {
            name,
            return_type: Some(ann),
            ..
        } = s
            && unwritten.contains(name)
            && let Some(twin) = twin_ret_ann(requests, name, ann)
        {
            *ann = twin;
        }
    }
}

/// The annotation of lifted local `field` of iterator class `class`,
/// declared `ann`: the twin's iterator class when the checker asked,
/// `any` when it asked for a field holding either class.
/// The step a `yield*` reads off its delegate (`__yieldstar_step_<n>`,
/// declared `__step_<g>`) follows the delegate (`__yieldstar_it_<n>`):
/// the twin's step carries an `any` value, which the original's typed
/// `value` slot would read as raw bits; an `any` delegate answers its
/// steps through the dynamic lane, so they are `any` too.
pub(super) fn twin_field_ann(ast: &Ast, class: &str, field: &str, ann: &str) -> Option<String> {
    let delegate = (field.strip_prefix("__yieldstar_step_")).map(|n| format!("__yieldstar_it_{n}"));
    let slot = delegate.as_deref().unwrap_or(field);
    if (ast.recompile_requests).contains(&either_field_request(class, slot)) {
        return Some(kw::any());
    }
    let key = twin_field_request(class, slot);
    if !ast.recompile_requests.contains(&key) {
        return None;
    }
    match delegate {
        Some(_) => (ann.strip_prefix("__step_"))
            .filter(|g| !g.starts_with(PREFIX))
            .map(|g| format!("__step_{PREFIX}{g}")),
        None => twin_iter_class(ann),
    }
}

/// Mint the twin of every top-level generator that needs one. True
/// when one was minted.
pub(super) fn mint_generator_any_twins(ast: &mut Ast) -> bool {
    let by_eid = super::desugar_generators_frame_link::wrappers_by_eid(ast);
    let mut linked = Vec::new();
    for s in &ast.stmts {
        if let Stmt::FnDecl {
            body,
            is_generator: true,
            ..
        } = s
        {
            super::desugar_generators_frame_link::nested_wrappers(ast, body, &by_eid, &mut linked);
        }
    }
    let escaped = escaped_names(ast);
    let handed_this = handed_this_names(ast);
    let tables = std::cell::OnceCell::new();
    let lossy = |params: &[Param]| {
        let t = tables.get_or_init(|| crate::check_pipeline::collect_type_alias_tables(ast));
        declares_lossy_slot(&t.aliases, &t.generic_alias_decls, params)
    };
    let sources: Vec<usize> = ast
        .stmts
        .iter()
        .enumerate()
        .filter_map(|(i, s)| match s {
            Stmt::FnDecl {
                name,
                type_params,
                params,
                body,
                is_generator: true,
                ..
            } if type_params.is_empty()
                && !name.starts_with(PREFIX)
                && (ast.recompile_requests.contains(name)
                    || (escaped.contains(name.as_str())
                        || handed_this.contains(name.as_str())
                            && !name.starts_with(super::stmt::GEN_METHOD_PREFIX))
                        && lossy(params))
                && !linked.iter().any(|(_, g)| g == name)
                && !holds_wrapper(ast, body, &by_eid) =>
            {
                Some(i)
            }
            _ => None,
        })
        .collect();
    drop(escaped);
    drop(handed_this);
    let minted = !sources.is_empty();
    for i in sources {
        mint_one(ast, i);
    }
    minted
}

/// Names read other than as the callee of a call, and the generator
/// each capturing expression's wrapper calls when the wrapper itself
/// is such a value. A generator expression bound by an unannotated
/// declaration whose name is only ever called stays a callee.
fn escaped_names(ast: &Ast) -> HashSet<&str> {
    let callees: HashSet<ExprId> = ast
        .exprs
        .iter()
        .filter_map(|e| match e {
            Expr::Call { callee, .. } => Some(*callee),
            _ => None,
        })
        .collect();
    let values: Vec<(ExprId, &str)> = ast
        .exprs
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            Expr::Ident(n) if !callees.contains(&ExprId(i as u32)) => {
                Some((ExprId(i as u32), n.as_str()))
            }
            _ => None,
        })
        .collect();
    let read_as_value: HashSet<&str> = values.iter().map(|(_, n)| *n).collect();
    let mut called_binding: HashSet<ExprId> = HashSet::new();
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::LetDecl {
            name,
            type_ann: None,
            init,
            ..
        } = s
            && !read_as_value.contains(name.as_str())
        {
            called_binding.insert(*init);
        }
    });
    let mut out: HashSet<&str> = values
        .iter()
        .filter(|(eid, _)| !called_binding.contains(eid))
        .map(|(_, n)| *n)
        .collect();
    for eid in ast.gen_fn_exprs.keys() {
        if callees.contains(eid) || called_binding.contains(eid) {
            continue;
        }
        if let Expr::ArrowFn { body, .. } = ast.get_expr(*eid)
            && let Some(Stmt::Return(Some(call))) = body.last()
            && let Expr::Call { callee, .. } = ast.get_expr(*call)
            && let Expr::Ident(n) = ast.get_expr(*callee)
        {
            out.insert(n.as_str());
        }
    }
    out
}

/// Names directly called with `this` among the arguments. Inside an
/// instance method that reads its receiver, the call is also in the
/// method's all-`any` receiver twin (`desugar_classes_generic_twin`),
/// where `this` is `any`; the checker would ask for the generator's
/// twin there and the whole program would compile a second time.
/// Minting it now costs one twin the prune drops when nothing reaches it.
/// A hoisted generator method is left to the request: its forwarder
/// hands it `this`, and its body may still read its home through the
/// marker the class desugar rewrites only in the original.
fn handed_this_names(ast: &Ast) -> HashSet<&str> {
    ast.exprs
        .iter()
        .filter_map(|e| match e {
            Expr::Call { callee, args } | Expr::OptCall { callee, args }
                if args.iter().any(|a| matches!(ast.get_expr(*a), Expr::This)) =>
            {
                match ast.get_expr(*callee) {
                    Expr::Ident(n) => Some(n.as_str()),
                    _ => None,
                }
            }
            _ => None,
        })
        .collect()
}

fn holds_wrapper(
    ast: &Ast,
    body: &[Stmt],
    by_eid: &std::collections::HashMap<crate::ast::ExprId, String>,
) -> bool {
    let mut ws = Vec::new();
    super::desugar_generators_frame_link::nested_wrappers(ast, body, by_eid, &mut ws);
    !ws.is_empty()
}

fn mint_one(ast: &mut Ast, idx: usize) {
    let Stmt::FnDecl {
        name,
        params,
        body,
        span,
        ..
    } = ast.stmts[idx].clone()
    else {
        return;
    };
    let mut cloner = BodyCloner::new(ast);
    let cloned_body = cloner.clone_stmts(&body);
    let twin_params: Vec<Param> = params
        .iter()
        .map(|p| Param {
            name: p.name.clone(),
            type_ann: Some(if p.is_rest { kw::ANY_ARRAY } else { kw::ANY }.to_string()),
            default: p.default.map(|d| cloner.clone_expr(d)),
            is_rest: p.is_rest,
        })
        .collect();
    super::clone_body_tables::migrate(&mut cloner);
    let twin = format!("{PREFIX}{name}");
    if let Some(&n) = ast.gen_param_destr_prefix.get(&name) {
        ast.gen_param_destr_prefix.insert(twin.clone(), n);
    }
    if let Some(info) = ast.gen_env_captures.get(&name).cloned() {
        ast.gen_env_captures.insert(twin.clone(), info);
    }
    if ast.async_generator_fns.contains(&name) {
        ast.async_generator_fns.insert(twin.clone());
    }
    ast.stmts.push(Stmt::FnDecl {
        name: twin,
        type_params: Vec::new(),
        params: twin_params,
        // the twin serves values of any kind, so its yields are `any`
        return_type: Some(kw::any()),
        body: cloned_body,
        is_generator: true,
        span,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(requests: &[String]) -> Ast {
        Ast {
            recompile_requests: requests.iter().cloned().collect(),
            ..Ast::default()
        }
    }

    #[test]
    fn step_field_follows_its_delegate() {
        let class = "__Gen%outer";
        let ast = asked(&[twin_field_request(class, "__yieldstar_it_3")]);
        let ann = |ast: &Ast, f: &str, a: &str| twin_field_ann(ast, class, f, a);
        assert_eq!(
            ann(&ast, "__yieldstar_it_3", "__Gen%h").as_deref(),
            Some("__Gen%__genany_h")
        );
        assert_eq!(
            ann(&ast, "__yieldstar_step_3", "__step_h").as_deref(),
            Some("__step___genany_h")
        );
        let ast = asked(&[either_field_request(class, "__yieldstar_it_3")]);
        assert_eq!(
            ann(&ast, "__yieldstar_it_3", "__Gen%h").as_deref(),
            Some("any")
        );
        assert_eq!(
            ann(&ast, "__yieldstar_step_3", "__step_h").as_deref(),
            Some("any")
        );
        assert_eq!(ann(&ast, "__yieldstar_step_4", "__step_h"), None);
    }

    #[test]
    fn a_generator_handed_this_is_named() {
        use crate::lexer::tokenize;
        const SRC: &str = "function* it(s: Box) { yield s; }
function* other(n: number) { yield n; }
class Box { iter() { return it(this); } count() { return other(1); } }
";
        let ast = crate::parser::parse(SRC, &tokenize(SRC).unwrap()).unwrap();
        let names = handed_this_names(&ast);
        assert!(names.contains("it"));
        assert!(!names.contains("other"));
    }

    #[test]
    fn a_retyped_return_stays_as_it_is() {
        let requests: HashSet<String> = [twin_ret_request("mk"), either_ret_request("both")].into();
        let twin = twin_ret_ann(&requests, "mk", "__Gen%h");
        assert_eq!(twin.as_deref(), Some("__Gen%__genany_h"));
        assert_eq!(twin_ret_ann(&requests, "mk", "__Gen%__genany_h"), None);
        assert_eq!(
            twin_ret_ann(&requests, "both", "any").as_deref(),
            Some("any")
        );
        assert_eq!(twin_ret_ann(&requests, "other", "__Gen%h"), None);
    }
}
