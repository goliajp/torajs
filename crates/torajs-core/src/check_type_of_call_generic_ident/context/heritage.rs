//! The base classes of a generic class instance, spelled in the type
//! parameters of the call that makes it.
//!
//! An expected type may name a base class: `const b: Base<string> =
//! new D()` of `class D<T = number> extends Base<T>`. TS infers `T`
//! from it by reading `D<T>` as the `Base<T>` it extends (spec
//! §4.15.2, inference against the base type), so the instance is a
//! `D<string>`.

use crate::ast::Ast;
use crate::ast::accessor_lookup::{parent_subst, seed_subst};
use crate::check::{Checker, Type};
use crate::check_type_ann::resolve_type_ann_full;

/// `ret`'s generic base classes, nearest first, each with the
/// arguments its heritage gives it in terms of `type_params`, which
/// `ret`'s own arguments are spelled in. The walk
/// stops at the first base that takes no type parameters: nothing
/// above it names them.
pub(super) fn bases(checker: &Checker, ast: &Ast, type_params: &[String], ret: &Type) -> Vec<Type> {
    let Type::ClassRef(key) = ret else {
        return Vec::new();
    };
    // the key's own arguments are spelled in `type_params`: a heritage
    // clause names the class's parameters, which mean those arguments
    // (`mk<X, T>(): D<T>` of `class D<X> extends Base<X[]>` gives
    // `Base<T[]>`, not mk's `X`)
    let Some((head, mut subst)) = seed_subst(ast, key) else {
        return Vec::new();
    };
    let mut class = head.to_string();
    let mut out = Vec::new();
    while let Some(Some(parent)) = ast.class_parents.get(&class)
        && out.len() < ast.class_parents.len()
    {
        let args = parent_subst(ast, &class, parent, &subst);
        if args.is_empty() {
            break;
        }
        let spelled: Vec<&str> = args.iter().map(|(_, a)| a.as_str()).collect();
        let ann = format!("{parent}<{}>", spelled.join("|"));
        let resolved = resolve_type_ann_full(
            &ann,
            &checker.aliases,
            type_params,
            &checker.generic_alias_decls,
        );
        let Some(base) = resolved else {
            break;
        };
        out.push(base);
        class = parent.clone();
        subst = args;
    }
    out
}
