//! The `URL` and `URLSearchParams` interfaces (URL Standard §6) as
//! TypeScript classes over the kernels of
//! `ssa_lower_call_class_synth::url` ([`super::url_src`] has the source
//! and how the two share a URL's href).
//!
//! Where the class alone does not answer as the interface does, the
//! checker records the argument and the hand-over to the lowerer
//! rewrites it ([`rewrite_args`]):
//!
//! - a `URL` object as the input or base of the constructor,
//!   `canParse` or `parse` reads as its `href`, which is what WebIDL's
//!   `USVString` conversion answers for it (its stringifier). The
//!   parameters stay `string`: a `string | URL` parameter would be
//!   lowered through the dynamic `any` lane and link the dynamic
//!   runtime into every program that uses `URL`;
//! - a `URL` handed to a console method prints as the inspect kernel
//!   lays it out, the way bun prints a `URL`;
//! - an `init` of `new URLSearchParams(init)` that is not a string
//!   reads as the serialization of its list ([`super::url_init`]), and
//!   so does one a subclass hands the constructor: the argument of
//!   its `super(init)`, or of its `new` when its constructor is the
//!   implicit one, which hands its arguments on unchanged.
//!
//! A `URL` or `URLSearchParams` the checker does not see at a print
//! site (inside another value, in an `any`, an instance of a subclass)
//! is printed by the runtime's value printer, which the statement after
//! each class tells which class tags are one. The link drops those
//! statements' kernels from a program that links no struct printer.
//!
//! The kernels raise the `TypeError`s (`flags` 2 asks the parse kernel
//! to raise for an input that is not a URL, `flags` 1 says a base is
//! given; the set kernel raises for an `href` that is not a URL), so
//! the classes construct no error object of their own and a program
//! that never throws one does not link the error machinery. The parser
//! does not do UTS #46 processing, so for an input whose domain needs
//! it the result is undecided. That is never answered as a success or
//! a failure: the constructor, `canParse`, `parse` and the `host` and
//! `hostname` setters throw a `TypeError` saying international domain
//! names are not supported yet, and so do `origin` and the `protocol`
//! setter for a `blob` URL whose inner URL's domain needs it.
//!
//! `URL` is injected for a program with a free read of it (or a read of
//! `globalThis.URL`), `URLSearchParams` for one with a free read of
//! that, or with a `URL` and a read of a member named `searchParams`,
//! and each for a program that reads its hidden binding, which the `url`
//! module re-exports it through ([`super::url_hidden`]); a program that
//! never reads either pays nothing for it. A program
//! that declares a class of either name keeps it and does not get that
//! one under that name: it gets it under an internal one only for the
//! `url` module, or for a `URL` whose `searchParams` it reads.

use std::collections::{HashMap, HashSet};

use super::super::{Ast, Expr, ExprId, toplevel_binds};
use super::{url_hidden, url_init, url_src};
use crate::check::Type;
pub(crate) use url_hidden::{
    HIDDEN, HIDDEN_PARAMS, class_name, is_hidden, reflected_name, shown_range,
};
use url_hidden::{INTERNAL, INTERNAL_PARAMS};

pub(crate) use super::url_init::spread_args;

pub(crate) const NAME: &str = "URL";
pub(crate) const PARAMS: &str = "URLSearchParams";
/// The member a program reads a URL's `URLSearchParams` through.
pub(super) const SEARCH_PARAMS: &str = "searchParams";
/// The helper the injected source declares beside the class; that the
/// program has it without having spelled it is what tells the injected
/// class from a program's own `URL`.
const HREF_FN: &str = "__URL_href";
/// The helper declared beside `URLSearchParams` (it makes the box a
/// `URL` shares with its `URLSearchParams`), which tells it apart the
/// same way.
const HREF_BOX: &str = "__URLHref_of";

/// Run only for a program that spells `URL`, `URLSearchParams` or
/// `searchParams` (the entry scan of `injected_globals`); `params` says
/// it spells either of the last two, `spelled` that it spells
/// `URLSearchParams`, without which no read of it can be free.
#[inline(never)]
pub(super) fn inject(ast: &mut Ast, params: bool, spelled: bool) {
    let (hidden, hidden_params) = url_hidden::take_aliases(ast);
    // a class the program declares under the global name itself takes
    // the injected one's name away, which is then declared as the
    // internal one
    let url_name = if unclaimed(ast, NAME) { NAME } else { INTERNAL };
    let url = hidden || (url_name == NAME && read_free(ast, NAME));
    let params_name = if unclaimed(ast, PARAMS) {
        PARAMS
    } else {
        INTERNAL_PARAMS
    };
    let with_params = params
        && (hidden_params
            || (params_name == PARAMS && spelled && read_free(ast, PARAMS))
            || (url && reads_search_params(ast)));
    if !url && !with_params {
        return;
    }
    let mut src = String::new();
    if with_params {
        let class = url_src::params_src(params_name);
        src = super::with_global_property_as(ast, &class, PARAMS, params_name);
        // the hidden binding hands the class on to be constructed with an
        // init of any form
        if hidden_params || constructs_from_non_literal(ast, params_name) {
            src.push_str(url_init::INIT_FN_SRC);
        }
        if hidden_params {
            src.push_str(&url_hidden::holder(PARAMS, params_name));
            url_hidden::construct_aliases_directly(ast, PARAMS, params_name);
        }
    }
    if url {
        src.push_str(url_src::HREF_FN_SRC);
        let class = url_src::url_class(with_params, url_name, params_name);
        src.push_str(&super::with_global_property_as(ast, &class, NAME, url_name));
        if hidden {
            src.push_str(&url_hidden::holder(NAME, url_name));
            url_hidden::construct_directly(ast, url_name);
            url_hidden::construct_aliases_directly(ast, NAME, url_name);
        }
    }
    let helpers = [
        HREF_FN,
        HREF_BOX,
        url_init::INIT_FN,
        INTERNAL,
        INTERNAL_PARAMS,
    ];
    let spelled = helpers.map(|n| ast.source_dunder_idents.contains(n));
    super::splice_in_front(ast, &src);
    for (name, spelled) in helpers.into_iter().zip(spelled) {
        if !spelled {
            ast.source_dunder_idents.remove(name);
        }
    }
}

/// The program has no binding or class of its own named `name`.
fn unclaimed(ast: &Ast, name: &str) -> bool {
    !toplevel_binds(ast, name) && !declares_class(ast, name)
}

/// Some `new URLSearchParams(init)` has an `init` that is not a string
/// literal, which the helper for an `init` of another form may read, or
/// the class is read other than by `new` (a subclass's heritage, whose
/// constructor hands the class an `init` of its own); `name` is the
/// name the class is declared as.
fn constructs_from_non_literal(ast: &Ast, name: &str) -> bool {
    ast.exprs.iter().any(|e| match e {
        Expr::New {
            class_name, args, ..
        } if class_name == name => {
            (args.first()).is_some_and(|&a| !matches!(ast.get_expr(a), Expr::String(_)))
        }
        Expr::Ident(n) => n == name,
        _ => false,
    })
}

/// Some member named `searchParams` is read by name, or the program
/// spells the name as a string a computed key may read it by.
fn reads_search_params(ast: &Ast) -> bool {
    (ast.exprs.iter()).any(|e| match e {
        Expr::Member { name, .. } => name == SEARCH_PARAMS,
        Expr::String(s) => s == SEARCH_PARAMS,
        _ => false,
    })
}

/// Whether the class `class` is the injected `URL` or `URLSearchParams`:
/// the program has the helper declared beside it without having spelled
/// it, and the class is declared under the name `class`.
fn is_injected(ast: &Ast, class: &str) -> bool {
    let (global, marker) = match class {
        NAME | INTERNAL => (NAME, HREF_FN),
        PARAMS | INTERNAL_PARAMS => (PARAMS, HREF_BOX),
        _ => return false,
    };
    !ast.source_dunder_idents.contains(marker)
        && toplevel_binds(ast, marker)
        && class_name(ast, global) == class
}

/// An instance of the class `class` passed to the function `callee`
/// reads as its `href`: the class is the injected `URL` and the callee
/// its constructor, `canParse` or `parse`.
pub(crate) fn href_arg(ast: &Ast, callee: &str, class: &str) -> bool {
    let static_method = (callee.strip_prefix("__sm_"))
        .and_then(|m| m.strip_prefix(class))
        .is_some_and(|m| m == "__canParse" || m == "__parse");
    let entry = static_method || callee.strip_prefix("__new_") == Some(class);
    entry && matches!(class, NAME | INTERNAL) && is_injected(ast, class)
}

/// Whether a console argument of type `ty` is an instance of the
/// injected `URL`, which prints through the inspect kernel.
pub(crate) fn printed(ast: &Ast, ty: &Type) -> bool {
    matches!(ty, Type::ClassRef(c) if matches!(c.as_str(), NAME | INTERNAL) && is_injected(ast, c))
}

/// How the hand-over rewrites an argument the checker recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ArgRead {
    /// `u` becomes `u.href`.
    Href,
    /// `u` becomes `__torajs_url_inspect(u.href)`.
    Printed,
    /// The `init` of `new URLSearchParams(init)` becomes the string
    /// with the same list.
    Init(super::url_init::Init),
}

/// How the argument `i` of the call of `callee`, the expression `arg` of
/// type `ty`, which the parameter does not take, reads: an instance of
/// the injected `URL` as its href where the `URL` entries take a
/// string, and an `init` of the injected `URLSearchParams` constructor
/// in one of its other forms as the string of its list.
pub(crate) fn arg_read(
    ast: &Ast,
    callee: &str,
    i: usize,
    arg: ExprId,
    ty: &Type,
) -> Option<ArgRead> {
    if let Type::ClassRef(c) = ty
        && href_arg(ast, callee, c)
    {
        return Some(ArgRead::Href);
    }
    if !init_slot(ast, callee, i) {
        return None;
    }
    super::url_init::form(ast, arg, ty).map(ArgRead::Init)
}

/// Whether the argument `i` of a call of `callee` is the `init` of the
/// injected `URLSearchParams` constructor: the first of a `new` of it or
/// of a subclass whose implicit constructor hands its arguments on to
/// it, or the first after `this` and `new.target` of the `super(...)`
/// call that reaches it.
pub(super) fn init_slot(ast: &Ast, callee: &str, i: usize) -> bool {
    let class = match i {
        0 => callee.strip_prefix("__new_"),
        2 => (callee.strip_prefix("__cm_")).and_then(|c| c.strip_suffix("__ctor")),
        _ => None,
    };
    let Some(class) = class else {
        return false;
    };
    let params = class_name(ast, PARAMS);
    forwards_to_params(ast, class, params) && is_injected(ast, params)
}

/// The class `class` is `URLSearchParams` (declared as `params`), or a
/// subclass of it whose constructor and every one between them is the
/// implicit one.
fn forwards_to_params<'a>(ast: &'a Ast, mut class: &'a str, params: &str) -> bool {
    for _ in 0..=ast.class_parents.len() {
        if class == params {
            return true;
        }
        if !ast.derived_default_ctor_classes.contains(class) {
            return false;
        }
        match ast.class_parents.get(class) {
            Some(Some(parent)) => class = parent,
            _ => return false,
        }
    }
    false
}

/// How the `init` of the injected `URLSearchParams` constructor `callee`
/// (argument `i`, the expression `arg` of type `ty`) reads when its type
/// may hold something other than a string: an `any` or a union is
/// handed to the helper rather than admitted as the string it may not
/// be. Inlined so a call with no `any` or union argument runs nothing
/// of it past the type test.
#[inline]
pub(crate) fn dynamic_init(
    ast: &Ast,
    callee: &str,
    i: usize,
    arg: ExprId,
    ty: &Type,
) -> Option<ArgRead> {
    let dynamic = match ty {
        Type::Any => true,
        Type::Union(members) => {
            (members.iter()).any(|m| !matches!(m, Type::String | Type::Undefined))
        }
        _ => false,
    };
    if !dynamic || !init_slot(ast, callee, i) {
        return None;
    }
    super::url_init::form(ast, arg, ty).map(ArgRead::Init)
}

/// Rewrites each recorded `(call, argument index, read)` in `ast`,
/// typing the expressions it makes in `types`.
pub(crate) fn rewrite_args(
    ast: &mut Ast,
    reads: HashSet<(ExprId, usize, ArgRead)>,
    types: &mut HashMap<ExprId, Type>,
) {
    let mut reads: Vec<_> = reads.into_iter().collect();
    reads.sort();
    for (call, i, read) in reads {
        let Expr::Call { args, .. } = ast.get_expr(call) else {
            continue;
        };
        let obj = args[i];
        if let ArgRead::Init(init) = read {
            let arg = super::url_init::rewrite(ast, obj, init, types);
            if let Expr::Call { args, .. } = &mut ast.exprs[call.0 as usize] {
                args[i] = arg;
            }
            continue;
        }
        let name = "href".to_string();
        let mut arg = ast.add_expr(Expr::Member { obj, name });
        types.insert(arg, Type::String);
        if read == ArgRead::Printed {
            let kernel = crate::ssa_lower_call_class_synth::url::INSPECT;
            let callee = ast.add_expr(Expr::Ident(kernel.to_string()));
            let kernel_ty = crate::ssa_lower_call_class_synth::url::kernel_ty(kernel);
            types.insert(callee, kernel_ty.expect("the inspect kernel is typed"));
            let args = vec![arg];
            arg = ast.add_expr(Expr::Call { callee, args });
            types.insert(arg, Type::String);
        }
        if let Expr::Call { args, .. } = &mut ast.exprs[call.0 as usize] {
            args[i] = arg;
        }
    }
}

/// Some read of `name` resolves past every scope of the program.
fn read_free(ast: &Ast, name: &str) -> bool {
    super::reads_through_global_object(ast, name)
        || (super::super::free_vars::free_vars_of_body(ast, &[], &ast.stmts).iter())
            .any(|n| n == name)
}

/// Some class declaration anywhere in the program is named `name`: a
/// nested one is hoisted to the top level later, where it would
/// collide with the injected class.
fn declares_class(ast: &Ast, name: &str) -> bool {
    let mut counts = std::collections::HashMap::new();
    let arrow_bodies = ast.exprs.iter().filter_map(|e| match e {
        Expr::ArrowFn { body, .. } => Some(body),
        _ => None,
    });
    for s in ast.stmts.iter().chain(arrow_bodies.flatten()) {
        super::super::hoist_nested_classes_census::count_class_decl_names(s, &mut counts);
    }
    counts.contains_key(name)
}

#[cfg(test)]
mod tests {
    use super::{href_arg, init_slot, inject, is_injected, printed};
    use crate::ast::{Ast, toplevel_binds};
    use crate::check::Type;
    use crate::{lexer, parser};

    /// (statements added, `URL` bound by the injection, `URLSearchParams`
    /// bound by the injection)
    fn injected(src: &str) -> (usize, bool, bool) {
        let mut ast = parsed(src);
        let before = ast.stmts.len();
        let user = ["URL", "URLSearchParams"].map(|n| toplevel_binds(&ast, n));
        let params = src.contains("URLSearchParams") || src.contains("searchParams");
        inject(&mut ast, params, src.contains("URLSearchParams"));
        (
            ast.stmts.len() - before,
            toplevel_binds(&ast, "URL") && !user[0],
            toplevel_binds(&ast, "URLSearchParams") && !user[1],
        )
    }

    fn parsed(src: &str) -> Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        parser::parse(src, &tokens).expect("parses")
    }

    #[test]
    fn a_free_read_injects_the_class() {
        assert_eq!(
            injected("console.log(new URL(\"a:b\").href);\n"),
            (3, true, false)
        );
        assert_eq!(
            injected("console.log(URL.canParse(\"a:b\"));\n"),
            (3, true, false)
        );
        // the read through the global object also defines the class on it
        let r = injected("console.log(typeof globalThis.URL);\n");
        assert_eq!(r, (4, true, false));
    }

    #[test]
    fn a_read_of_search_params_brings_url_search_params() {
        let both = "console.log(new URL(\"a:b\").searchParams);\n";
        let (added, url, params) = injected(both);
        assert!(added > 3 && url && params);
        let alone = "console.log(new URLSearchParams(\"a=b\"));\n";
        let (added, url, params) = injected(alone);
        assert!(added > 0 && !url && params);
        // a member of that name on something else, without a URL
        let other = "const o = { searchParams: 1 };\nconsole.log(o.searchParams);\n";
        assert_eq!(injected(other), (0, false, false));
        // read by destructuring or by a computed key
        for src in [
            "const { searchParams } = new URL(\"a:b\");\nconsole.log(searchParams);\n",
            "console.log(new URL(\"a:b\")[\"searchParams\"]);\n",
            "const k = \"searchParams\";\nconsole.log(new URL(\"a:b\")[k]);\n",
        ] {
            let mut ast = parsed(src);
            crate::ast::injected_globals::inject_web_globals(&mut ast);
            assert!(toplevel_binds(&ast, "URLSearchParams"), "{src}");
        }
    }

    #[test]
    fn only_an_init_other_than_a_string_literal_brings_the_init_helper() {
        let helper = |src: &str| {
            let mut ast = parsed(src);
            inject(&mut ast, true, true);
            toplevel_binds(&ast, super::url_init::INIT_FN)
        };
        assert!(!helper("console.log(new URLSearchParams(\"a=b\"));\n"));
        assert!(!helper("console.log(new URLSearchParams());\n"));
        assert!(helper(
            "const s = \"a=b\";\nconsole.log(new URLSearchParams(s));\n"
        ));
        assert!(helper("console.log(new URLSearchParams({ a: \"b\" }));\n"));
        // a subclass's constructor hands the class an init of its own
        assert!(helper(
            "class Q extends URLSearchParams {}\nconsole.log(new Q(\"a=b\"));\n"
        ));
    }

    #[test]
    fn a_subclass_hands_its_init_on() {
        let mut ast = parsed("console.log(new URLSearchParams(\"a=b\"));\n");
        inject(&mut ast, true, true);
        let parents = [
            ("Q", "URLSearchParams"),
            ("Q2", "Q"),
            ("R", "URLSearchParams"),
        ];
        for (c, p) in parents {
            ast.class_parents.insert(c.into(), Some(p.into()));
        }
        (ast.derived_default_ctor_classes).extend(["Q".into(), "Q2".into()]);
        assert!(init_slot(&ast, "__new_URLSearchParams", 0));
        assert!(init_slot(&ast, "__new_Q", 0));
        assert!(init_slot(&ast, "__new_Q2", 0));
        assert!(!init_slot(&ast, "__new_Q", 1));
        // `R` declares a constructor of its own, which takes what it says
        assert!(!init_slot(&ast, "__new_R", 0));
        assert!(init_slot(&ast, "__cm_URLSearchParams__ctor", 2));
        assert!(init_slot(&ast, "__cm_Q__ctor", 2));
        assert!(!init_slot(&ast, "__cm_R__ctor", 2));
        assert!(!init_slot(&ast, "__cm_URLSearchParams__ctor", 0));
        assert!(!init_slot(&ast, "__new_Other", 0));
    }

    #[test]
    fn no_free_read_injects_nothing() {
        assert_eq!(injected("console.log(1);\n"), (0, false, false));
        let local = "function f(URL: number) { return URL; }\nf(1);\n";
        assert_eq!(injected(local), (0, false, false));
        let own = "class URL {}\nconsole.log(new URL());\n";
        assert_eq!(injected(own), (0, false, false));
        let nested = "function f() { class URL {} return URL; }\nconsole.log(f());\n";
        assert_eq!(injected(nested), (0, false, false));
        let own_params = "class URLSearchParams {}\nconsole.log(new URLSearchParams());\n";
        assert_eq!(injected(own_params), (0, false, false));
    }

    #[test]
    fn only_the_injected_classes_are_told_apart() {
        let mut ast = parsed("const u = new URL(\"a:b\");\nconsole.log(u.searchParams);\n");
        inject(&mut ast, true, true);
        assert!(is_injected(&ast, "URL"));
        assert!(is_injected(&ast, "URLSearchParams"));
        assert!(!is_injected(&ast, "Other"));
        assert!(href_arg(&ast, "__new_URL", "URL"));
        assert!(href_arg(&ast, "__sm_URL__canParse", "URL"));
        assert!(!href_arg(&ast, "__new_URL", "URLSearchParams"));
        assert!(!href_arg(&ast, "f", "URL"));
        assert!(printed(&ast, &Type::ClassRef("URL".into())));
        assert!(!printed(&ast, &Type::ClassRef("URLSearchParams".into())));
        let mut own = parsed("class URL { pathname = \"\"; }\nnew URL().pathname = \"x\";\n");
        inject(&mut own, false, false);
        assert!(!is_injected(&own, "URL"));
        // a program that spells the helper's name itself is not told apart
        let mut spelled = parsed("const __URL_href = 1;\nconsole.log(new URL(\"a:b\"));\n");
        inject(&mut spelled, false, false);
        assert!(!is_injected(&spelled, "URL"));
    }
}
