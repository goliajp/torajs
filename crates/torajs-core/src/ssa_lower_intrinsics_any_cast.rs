//! Pass 0 `declare_intrinsic` group: checked casts from `any` into an
//! annotated typed slot (RFC 20260922-any-to-typed-checked-cast, S2
//! kernels in `torajs-anyvalue::anyv_cast`).
//!
//! Every kernel takes the value and a Str literal naming the slot; a
//! value not of the slot's type records a pending TypeError, so each
//! call is followed by the lowering's throw check.

use crate::ssa::Kernel;
use crate::ssa::{Module, Type};
use crate::ssa_lower::declare_intrinsic;

pub(crate) struct AnyCastIds {
    /// `number` slot: the number itself, or NaN after the reject.
    pub anyv_cast_number: Kernel,
    /// `boolean` slot.
    pub anyv_cast_bool: Kernel,
    /// `string` slot: an owned Str, or NULL after the reject.
    pub anyv_cast_str: Kernel,
    /// The `string | undefined` variant: the union's other member
    /// passes as the Str slot's undefined sentinel.
    pub anyv_cast_str_or_undef: Kernel,
    /// One heap family by tag: the cell with +1, or NULL.
    pub anyv_cast_cell: Kernel,
    /// An object-layout slot, or an array of them `(value, cast plan,
    /// vtables, site)`: the cell with +1, a fresh cell copied from an
    /// object of the slot's type, a nullish spelling, or NULL.
    pub anyv_cast_obj: Kernel,
}

pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) -> AnyCastIds {
    let mut decl = |name: &'static str, params: &[Type], ret: Type| {
        declare_intrinsic(module, fn_table, name, params, ret)
    };
    AnyCastIds {
        anyv_cast_number: decl(
            "__torajs_anyv_cast_number",
            &[Type::Any, Type::Str],
            Type::F64,
        ),
        anyv_cast_bool: decl(
            "__torajs_anyv_cast_bool",
            &[Type::Any, Type::Str],
            Type::Bool,
        ),
        anyv_cast_str: decl("__torajs_anyv_cast_str", &[Type::Any, Type::Str], Type::Str),
        anyv_cast_str_or_undef: decl(
            "__torajs_anyv_cast_str_or_undef",
            &[Type::Any, Type::Str],
            Type::Str,
        ),
        anyv_cast_cell: decl(
            "__torajs_anyv_cast_cell",
            &[Type::Any, Type::I64, Type::Str],
            Type::Ptr,
        ),
        anyv_cast_obj: decl(
            "__torajs_anyv_cast_obj",
            &[Type::Any, Type::I64, Type::Ptr, Type::Str],
            Type::Ptr,
        ),
    }
}

/// The object cast kernels only some programs call: [`declare_members`],
/// [`declare_own`], [`declare_crossed`], [`declare_priv_admitted`] and
/// [`declare_as_is`] each declare theirs when the program may.
pub(crate) fn declare_on_demand(
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    ast: &crate::ast::Ast,
    interim: bool,
) {
    declare_members(module, fn_table, ast);
    declare_own(module, fn_table, ast);
    declare_crossed(module, fn_table, ast);
    declare_priv_admitted(module, fn_table, ast);
    declare_as_is(module, fn_table, ast);
    declare_intrinsic(
        module,
        fn_table,
        CHECK_FN,
        &[Type::Any, Type::Str],
        Type::Void,
    );
    // interim-shape-check: goes with `ssa_lower_assign_slot_fit::interim_shape_check`, declared
    // only where the throw scan found a tested cell slot, so no other program's functions renumber
    if interim {
        let params = [Type::Any, Type::I64, Type::Str];
        declare_intrinsic(module, fn_table, INTERIM_CHECK_CELL, &params, Type::Void);
    }
}

/// The check of an `any` value written into a function slot
/// (`ssa_lower_checked_cast`).
pub(crate) const CHECK_FN: &str = "__torajs_anyv_check_fn";

/// interim-shape-check: the check of an `any` value written into a
/// single-family heap slot (`ssa_lower_assign_slot_fit::interim_shape_check`).
pub(crate) const INTERIM_CHECK_CELL: &str = "__torajs_anyv_interim_check_cell";

/// The object cast of a plan with an optional member among its fields,
/// which the emitters find by name (`ssa_lower_checked_cast::plan_emit`,
/// the boxed entries' parameter casts). Only a program that writes an
/// optional member (`m?`) has such a plan, so no other declares it.
fn declare_members(module: &mut Module, fn_table: &mut crate::ssa::FnTable, ast: &crate::ast::Ast) {
    if ast.optional_members.none() {
        return;
    }
    let params = [Type::Any, Type::I64, Type::Ptr, Type::Str];
    declare_intrinsic(module, fn_table, MEMBERS_CAST, &params, Type::Ptr);
}

pub(crate) const MEMBERS_CAST: &str = "__torajs_anyv_cast_obj_members";

/// The object cast of a plan with a class node listing its
/// prototype-chain keys (`ssa_lower_checked_cast::plan::proto_keys`),
/// and the same with an optional member as well. Only a program with a
/// class method or accessor has such a plan, so no other declares them.
fn declare_own(module: &mut Module, fn_table: &mut crate::ssa::FnTable, ast: &crate::ast::Ast) {
    let methods = (ast.stmts.iter())
        .any(|s| matches!(s, crate::ast::Stmt::FnDecl { name, .. } if name.starts_with("__cm_")));
    if !(methods || !ast.accessor_getters.is_empty() || !ast.accessor_setters.is_empty()) {
        return;
    }
    let params = [Type::Any, Type::I64, Type::Ptr, Type::Str];
    declare_intrinsic(module, fn_table, OWN_CAST, &params, Type::Ptr);
    if !ast.optional_members.none() {
        declare_intrinsic(module, fn_table, MEMBERS_OWN_CAST, &params, Type::Ptr);
    }
}

pub(crate) const OWN_CAST: &str = "__torajs_anyv_cast_obj_own";
pub(crate) const MEMBERS_OWN_CAST: &str = "__torajs_anyv_cast_obj_members_own";

/// The kernels of a program whose checker admitted an instance of one
/// class into another (`Ast::class_crossings`): the object cast of a
/// plan with a class node carrying a crossing flag
/// (`ssa_lower_checked_cast::plan::class_tags`), the write of a heap
/// value admitted into a field, and the write of an `any` value into an
/// `any[]` slot (`ssa_lower_assign_member_any::admitted`).
/// No other program declares them.
fn declare_crossed(module: &mut Module, fn_table: &mut crate::ssa::FnTable, ast: &crate::ast::Ast) {
    if ast.no_crossing() {
        return;
    }
    let params = [Type::Any, Type::I64, Type::Ptr, Type::Str];
    declare_intrinsic(module, fn_table, OPEN_CAST, &params, Type::Ptr);
    let params = [Type::Ptr, Type::Ptr, Type::I64, Type::I64, Type::I64];
    declare_intrinsic(module, fn_table, ADMITTED_SET, &params, Type::Void);
    let params = [
        Type::Ptr,
        Type::Ptr,
        Type::I64,
        Type::I64,
        Type::I64,
        Type::I64,
    ];
    declare_intrinsic(module, fn_table, ARR_SLOT_SET, &params, Type::Void);
}

/// The private write of a heap value of the field's own type through
/// an `any` receiver (`ssa_lower_assign_member_any::admitted`); only a
/// program with a private name declares it.
fn declare_priv_admitted(
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    ast: &crate::ast::Ast,
) {
    if ast.class_private_scopes.is_empty() {
        return;
    }
    let params = [Type::Ptr, Type::Ptr, Type::I64, Type::I64, Type::I64];
    declare_intrinsic(module, fn_table, PRIV_ADMITTED_SET, &params, Type::Void);
}

pub(crate) const OPEN_CAST: &str = "__torajs_anyv_cast_obj_open";
pub(crate) const ADMITTED_SET: &str = "__torajs_any_member_set_admitted";
pub(crate) const PRIV_ADMITTED_SET: &str = "__torajs_any_member_set_priv_admitted";
pub(crate) const ARR_SLOT_SET: &str = "__torajs_any_member_set_arr";

/// The object cast entries a compiled plan may need beyond the plain
/// one, as declared in the program.
#[derive(Clone, Copy)]
pub(crate) struct ObjCastEntries {
    members: Option<Kernel>,
    own: Option<Kernel>,
    members_own: Option<Kernel>,
    open: Option<Kernel>,
}

impl ObjCastEntries {
    pub(crate) fn find(fn_table: &crate::ssa::FnTable) -> ObjCastEntries {
        ObjCastEntries {
            members: fn_table.kernel(MEMBERS_CAST),
            own: fn_table.kernel(OWN_CAST),
            members_own: fn_table.kernel(MEMBERS_OWN_CAST),
            open: fn_table.kernel(OPEN_CAST),
        }
    }

    /// The entry casting by a plan with an optional member (`members`),
    /// a class node listing prototype-chain keys (`own`) and a class
    /// node carrying a crossing flag (`crossed`, whose entry reads the
    /// other two as well); `plain` when it has none.
    pub(crate) fn pick(self, plain: Kernel, (members, own, crossed): (bool, bool, bool)) -> Kernel {
        let entry = match (members, own) {
            _ if crossed => self.open,
            (false, false) => return plain,
            (true, false) => self.members,
            (false, true) => self.own,
            (true, true) => self.members_own,
        };
        entry.expect("a program with such a plan declares its cast")
    }
}

/// The object cast of a slot a value crosses as it is or not at all
/// (`ssa_lower_checked_cast::plan::uncast`): an interface dispatching
/// through witness rows, a class rooted in an exotic builtin. Only a
/// program with one of those has such a slot, so no other declares it.
fn declare_as_is(module: &mut Module, fn_table: &mut crate::ssa::FnTable, ast: &crate::ast::Ast) {
    if ast.iface_slots.layouts().next().is_none() && ast.exotic_parent.is_empty() {
        return;
    }
    let params = [Type::Any, Type::I64, Type::Ptr, Type::Str];
    declare_intrinsic(module, fn_table, AS_IS_CAST, &params, Type::Ptr);
}

pub(crate) const AS_IS_CAST: &str = "__torajs_anyv_cast_obj_as_is";
