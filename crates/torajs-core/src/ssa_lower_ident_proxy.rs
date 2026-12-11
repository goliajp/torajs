//! The global `Proxy` read as a value (§28.2.1): every bare read of
//! the name that no user binding shadows becomes one call to the
//! runtime kernel that hands out the %Proxy% constructor object, so
//! it can be stored, passed, compared, constructed and called.
//!
//! `new Proxy(..)`, `Proxy.revocable(..)`, `typeof Proxy` and
//! `x instanceof Proxy` never reach here. A read that is the object
//! of a member access (`Proxy.revocable`, `Proxy.length`,
//! `Proxy[k]`) is still refused: the checker types those members on
//! its own, and they open only once that typing agrees with the
//! value's runtime shape.

use std::collections::HashSet;

use crate::ast::{Ast, Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

const CTOR_VALUE: &str = "__torajs_proxy_ctor_value";

/// Declares the kernel only for programs that name `Proxy`.
pub(crate) fn declare(
    module: &mut crate::ssa::Module,
    fn_table: &mut crate::ssa::FnTable,
    ast: &crate::ast::Ast,
) {
    // a bare `Proxy` sets `program_reparents`, so a false flag skips the scan
    let names_proxy = ast.program_reparents
        && (ast.exprs.iter()).any(|e| matches!(e, Expr::Ident(n) if n == "Proxy"));
    if names_proxy {
        crate::ssa_lower::declare_intrinsic(module, fn_table, CTOR_VALUE, &[Type::I64], Type::Any);
    }
}

/// Does the program read the global `Proxy` as a value anywhere: an
/// identifier `Proxy` that is not the object of a member access, the
/// operand of `typeof`, or the right side of `instanceof`. Shadowing
/// is not looked at, so the answer may say yes too often but never
/// misses a read that [`read`] lowers to a kernel call.
pub(crate) fn reads_value(ast: &Ast) -> bool {
    let mut not_values = HashSet::new();
    for e in &ast.exprs {
        match e {
            Expr::Member { obj, .. }
            | Expr::OptChain { obj, .. }
            | Expr::Index { obj, .. }
            | Expr::OptIndex { obj, .. } => {
                not_values.insert(*obj);
            }
            Expr::TypeOf { expr } => {
                not_values.insert(*expr);
            }
            Expr::InstanceOf { rhs, .. } => {
                not_values.insert(*rhs);
            }
            _ => {}
        }
    }
    (ast.exprs.iter().enumerate()).any(|(i, e)| {
        matches!(e, Expr::Ident(n) if n == "Proxy") && !not_values.contains(&ExprId(i as u32))
    })
}

/// The constructor value for the bare read `eid`.
pub(crate) fn read(ctx: &mut LowerCtx<'_>, eid: ExprId) -> Operand {
    let member_object = (ctx.ast.exprs.iter()).any(|e| {
        matches!(e, Expr::Member { obj, .. } | Expr::OptChain { obj, .. }
            | Expr::Index { obj, .. } | Expr::OptIndex { obj, .. } if *obj == eid)
    });
    let kernel = ctx.fn_table.kernel(CTOR_VALUE);
    let tag = crate::ssa_lower_pass_0_5::proxy_ctor_tag(ctx.ast, ctx.class_name_to_tag);
    let (Some(fid), Some(tag)) = (kernel.filter(|_| !member_object), tag) else {
        crate::unsupported::unsupported("the Proxy constructor read as a value".to_string());
    };
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::call(fid, vec![Operand::ConstI64(i64::from(tag))]),
        Type::Any,
        None,
    );
    Operand::Value(v)
}

#[cfg(test)]
mod tests {
    use super::reads_value;
    use crate::{lexer, parser};

    fn reads(src: &str) -> bool {
        let tokens = lexer::tokenize(src).expect("lexes");
        let ast = parser::parse(src, &tokens).expect("parses");
        reads_value(&ast)
    }

    #[test]
    fn constructing_naming_a_member_or_testing_the_type_is_no_value_read() {
        for src in [
            "const t = {}; const h = {}; const p = new Proxy(t, h);",
            "const t = {}; const h = {}; const r = Proxy.revocable(t, h);",
            "const s = typeof Proxy;",
            "const x: any = {}; const b = x instanceof Proxy;",
        ] {
            assert!(!reads(src), "{src}");
        }
    }

    #[test]
    fn storing_passing_listing_or_returning_it_is_a_value_read() {
        for src in [
            "const P = Proxy;",
            "function f(x: any): void {} f(Proxy);",
            "const a = [Proxy];",
            "function g(): any { return Proxy; }",
        ] {
            assert!(reads(src), "{src}");
        }
    }
}
