use super::super::hoist_gen_fn_exprs_self_write::ctor_field_inits;
use super::super::{Ast, ClassCtor, ClassMethod, StaticInit};
use super::frames::rename_in_frame;
use super::{rename_in_expr, rename_in_fn, rename_in_stmts};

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
        // the instance field initializers spliced into the constructor
        // run in the class scope (§15.7.10), where a parameter spelled
        // like the old name does not reach
        let fields = ctor_field_inits(ast, &c.body);
        let (head, rest) = c.body.split_at_mut(fields.end);
        let (head, inits) = head.split_at_mut(fields.start);
        rename_in_stmts(ast, inits, old, new);
        rename_in_frame(ast, &c.params, [head, rest], old, new);
    }
    for m in methods.iter_mut().chain(static_methods.iter_mut()) {
        rename_in_fn(ast, &m.params, &mut m.body, old, new);
    }
    for si in static_init {
        match si {
            StaticInit::Field(f) => rename_in_expr(ast, f.init, old, new),
            StaticInit::Block(v) => rename_in_stmts(ast, v, old, new),
        }
    }
}
