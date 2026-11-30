//! The slot type a lifted local takes when its declaration wrote no
//! annotation, read off the initializer.
//!
//! The reading is a guess made before anything is checked. The checker
//! types the initializer when it checks the lift's own store
//! (`this.x = init`), and where its type differs from the guess it asks
//! for the field to take its type instead ([`guessed_field_request`]);
//! the driver compiles the program again with the request seeded, and
//! [`lifted_ann`] answers it. A wrong guess then costs one more compile
//! rather than a refused store or a value read at the wrong layout. A
//! class still asked about once answered takes `any` for every such
//! local. A local the program annotated is no guess, and is never asked
//! about.

use crate::ast::desugar_generators_walkers::LiftCtx;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check_assign_target::{class_any_request, guessed_field_request};

/// The annotation the checker asked lifted local `field` of `class` to
/// take, when it asked: `any` for a class it asked about as a whole,
/// but for the parser's for-of counter, which is a number whatever the
/// class holds. A field asked twice in one round with different types
/// (two clones of a generic generator reading it otherwise) takes `any`,
/// which holds either.
fn requested_ann(ast: &Ast, class: &str, field: &str) -> Option<String> {
    if ast.recompile_requests.is_empty() {
        return None;
    }
    if !field.starts_with("__forof_i_")
        && ast.recompile_requests.contains(&class_any_request(class))
    {
        return Some(kw::any());
    }
    let prefix = guessed_field_request(class, field, "");
    let mut asked = (ast.recompile_requests.iter()).filter_map(|r| r.strip_prefix(&prefix));
    let first = asked.next()?;
    Some(match asked.next() {
        Some(_) => kw::any(),
        None => first.to_string(),
    })
}

/// The slot type of the lifted `let` / `const` / `var` field `name`: the
/// annotation the program wrote, else the one the checker asked for,
/// else the guess off `init`. A field the program gave a type is
/// recorded as such, the one kind the checker never asks about: a
/// written annotation is kept whatever the checker would ask.
pub(super) fn lifted_ann(
    ast: &mut Ast,
    name: &str,
    type_ann: Option<&String>,
    init: ExprId,
    ctx: &LiftCtx,
) -> String {
    if type_ann.is_some() {
        (ast.field_modifiers).mark_lifted_annotated(&ctx.machine_class, name.into());
    } else if let Some(asked) = requested_ann(ast, &ctx.machine_class, name) {
        return asked;
    }
    local_ann(ast, name, type_ann, init, ctx)
}

pub(super) fn local_ann(
    ast: &Ast,
    name: &str,
    type_ann: Option<&String>,
    init: ExprId,
    ctx: &LiftCtx,
) -> String {
    type_ann.cloned().unwrap_or_else(|| {
        // Knife 2a — an untyped alias of `arguments` lifts as
        // `any`: the capture rewrite turns the init into the
        // any-typed `this.arguments` field read, and the
        // historical "number" fallback would pin the lifted
        // field's type wrong (`.length on Number`).
        if matches!(ast.get_expr(init), Expr::Ident(nm)
            if nm == "arguments" || nm == crate::ast::GEN_ARGV_PARAM)
        {
            kw::any()
        } else if crate::ast::free_vars::free_vars_of_body(
            ast,
            &[],
            std::slice::from_ref(&Stmt::Expr(init)),
        )
        .iter()
        .any(|n| n.starts_with("__yx_"))
        {
            // RFC 20260802-yield-expr-hoist — an untyped local
            // whose init reads a hoisted yield-resumption temp
            // (`__yx_*`, always any) rides the any lane; the
            // "number" fallback would pin the lifted field's
            // type against whatever next() actually sends.
            kw::any()
        } else if matches!(ast.get_expr(init), Expr::Uninit) {
            // 422-01 — `let v;` (no init, no ann): the binding
            // starts undefined and takes whatever a later
            // assignment sends (`v = yield ...` most often).
            // Pinning number cannot even hold the initial
            // undefined; the field is an any slot by shape.
            kw::any()
        } else if name.starts_with("__forof_src_")
            || name.starts_with("__forof_destr_")
            || name.starts_with("__ary_src_")
            || name.starts_with("__nested_destr_")
        {
            // r283 — the parser's for-of / destructure desugar
            // temps carry NO annotation (checker-inferred
            // outside a generator: the hoisted source array,
            // the destructured loop element, and the pattern-
            // unpack aliases); lifted to fields the "number"
            // fallback pinned them against their array/element
            // inits (t262 for-await-of dstr family, 366-case
            // cluster "field is Number, value is Array(...)"
            // plus the plain-generator `for (const [a] of
            // [[7]])` shape). `__forof_i_N` stays on the
            // number fallback — it really is the counter.
            kw::any()
        } else {
            // D0 (RFC 20260805-async-fn-state-machine) — ask
            // the initializer. `number` was right for the loop
            // counters a hand-written generator lifts and
            // wrong for everything else a body can hold: a
            // `function*` with `const xs = [1, 2]` in it does
            // not compile today ("field is Number, value is
            // Array(Number)"). The carve-outs above outrank
            // this — each is a deliberate `any` for a slot
            // whose value the syntax cannot see (a resumption
            // temp, an `arguments` alias) — and `number`
            // stays as what is left when the sniff declines,
            // so every shape it cannot read keeps today's
            // behaviour.
            crate::ast::desugar_generators_field_ann::field_ann(ast, init, ctx).unwrap_or_else(
                || {
                    // r454 / r633 / r642 — a source the sniff
                    // cannot read (a dstr-assignment temp, a
                    // free Ident, a builtin call, a fn-expr, a
                    // thenable literal, a Boolean off a class
                    // instance) is an `any` slot: `number` here
                    // was a guess, and each wrong guess was a
                    // refused field. Only the parser's for-of
                    // counter temp is known to be a number.
                    if name.starts_with("__forof_i_") {
                        kw::number()
                    } else {
                        kw::any()
                    }
                },
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::requested_ann;
    use crate::ast::Ast;
    use crate::check_assign_target::{class_any_request, guessed_field_request};

    fn asked(requests: &[String]) -> Ast {
        Ast {
            recompile_requests: requests.iter().cloned().collect(),
            ..Ast::default()
        }
    }

    #[test]
    fn one_request_types_the_field_and_two_make_it_any() {
        let class = "__Gen%g";
        let one = asked(&[guessed_field_request(class, "m", "any[]")]);
        assert_eq!(requested_ann(&one, class, "m").as_deref(), Some("any[]"));
        assert_eq!(requested_ann(&one, class, "n"), None);
        assert_eq!(requested_ann(&one, "__Gen%h", "m"), None);
        let two = asked(&[
            guessed_field_request(class, "m", "any[]"),
            guessed_field_request(class, "m", "string[]"),
        ]);
        assert_eq!(requested_ann(&two, class, "m").as_deref(), Some("any"));
    }

    #[test]
    fn a_class_asked_as_a_whole_types_its_locals_any_but_the_counter() {
        let class = "__Gen%g";
        let ast = asked(&[
            guessed_field_request(class, "m", "any[]"),
            class_any_request(class),
        ]);
        assert_eq!(requested_ann(&ast, class, "m").as_deref(), Some("any"));
        assert_eq!(requested_ann(&ast, class, "p").as_deref(), Some("any"));
        assert_eq!(requested_ann(&ast, class, "__forof_i_0"), None);
        assert_eq!(requested_ann(&ast, "__Gen%__genany_g", "m"), None);
    }

    #[test]
    fn a_longer_field_name_is_another_field() {
        let class = "__Gen%g";
        let ast = asked(&[guessed_field_request(class, "mm", "string")]);
        assert_eq!(requested_ann(&ast, class, "m"), None);
    }
}
