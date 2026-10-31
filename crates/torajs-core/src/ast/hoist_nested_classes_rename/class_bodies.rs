use super::super::{Ast, ClassCtor, ClassMethod, StaticInit};
use super::{rename_in_expr, rename_in_stmts};

pub(super) fn rename_in_bodies(
    ast: &mut Ast,
    ctor: &mut Option<ClassCtor>,
    methods: &mut [ClassMethod],
    static_methods: &mut [ClassMethod],
    static_init: &mut [StaticInit],
    old: &str,
    new: &str,
) {
    if let Some(c) = ctor {
        rename_in_stmts(ast, &mut c.body, old, new);
    }
    for m in methods.iter_mut().chain(static_methods.iter_mut()) {
        rename_in_stmts(ast, &mut m.body, old, new);
    }
    for si in static_init {
        match si {
            StaticInit::Field(f) => rename_in_expr(ast, f.init, old, new),
            StaticInit::Block(v) => rename_in_stmts(ast, v, old, new),
        }
    }
}
