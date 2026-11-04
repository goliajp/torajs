//! The cell that makes a script's top-level `var` an own property of
//! the global object over its data global slot (RFC
//! 20260912-global-var-cell): where the bind is emitted from, the
//! bind itself, and the representation word the cell reads the slot
//! as.

use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// Where a global-var cell bind is being emitted from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BindSite {
    /// The top-level declaration's store — a written `var` binds here,
    /// so the property exists from instantiation (§16.1.7).
    Declaration,
    /// An assignment to the global slot — a synthesized implicit
    /// global binds here, so the property exists from the first write
    /// (§9.1.1.4.6 creates it then, and a `delete this.x` between two
    /// writes sees it created again). The slot holds nothing the
    /// program meant: this is the `x = x` self-assignment the `var`
    /// hoist mints for an init-less eval / Script `var`, so over an
    /// existing property the PROPERTY's value is the binding's.
    Write,
    /// An assignment whose value the slot already holds — a real
    /// `x = e`. Over an existing data property the binding takes the
    /// property (attributes kept) but NOT its value: the kernel used
    /// to copy the property's value back into the slot after the
    /// store, so `defineProperty(this, "q", {value: 0, writable:
    /// true, …}); q = 3` read back 0 (rotation 639).
    WriteAssigned,
}

/// RFC 20260912-global-var-cell — §16.1.7 step 17: a script's
/// top-level `var` becomes an own property of the global object over
/// the slot just stored. The hoisted `: any` prelude runs before the
/// first user statement, so the property exists from instantiation;
/// an escape-hatch typed `var` binds where its declaration runs (a
/// typed slot has no reflectable value before its init).
pub(crate) fn emit_script_global_var_bind(
    ctx: &mut LowerCtx,
    name: &str,
    slot_ty: Type,
    ptr: crate::ssa::ValueId,
    site: BindSite,
) {
    let Some(flavor) = ctx.ast.script_global_var_names.get(name).copied() else {
        return;
    };
    // An eval's / Script's `var` binds where its text ran: the hoist
    // left a write at that site (`var_hoist_eval_sites`).
    let binds_here = match flavor {
        crate::ast::ScriptGlobalVar::Declared | crate::ast::ScriptGlobalVar::Function => {
            site == BindSite::Declaration
        }
        crate::ast::ScriptGlobalVar::Implicit
        | crate::ast::ScriptGlobalVar::EvalVar
        | crate::ast::ScriptGlobalVar::ScriptVar
        | crate::ast::ScriptGlobalVar::EvalFn
        | crate::ast::ScriptGlobalVar::ScriptFn => site != BindSite::Declaration,
    };
    if !binds_here {
        return;
    }
    // A function declaration's hidden slot binds under the FUNCTION's
    // name (knife 3 of the RFC; `script_global_fns`).
    let is_function = matches!(
        flavor,
        crate::ast::ScriptGlobalVar::Function
            | crate::ast::ScriptGlobalVar::EvalFn
            | crate::ast::ScriptGlobalVar::ScriptFn
    );
    let name = if is_function {
        name.strip_prefix(crate::ast::script_global_fns::SCRIPT_GLOBAL_FN_SLOT_PREFIX)
            .expect("a function-flavoured slot carries the prefix")
    } else {
        name
    };
    // `torajs_dynobj::global_cell::KIND_*`; bit 8 asks for a
    // configurable property, bit 9 marks a binding with no bare
    // compiled writer, bit 10 a function binding, bit 11 a store
    // whose value the slot already holds, bit 12 an implicit global
    // (the kernel's contract).
    let configurable: i64 = match flavor {
        crate::ast::ScriptGlobalVar::Declared
        | crate::ast::ScriptGlobalVar::Function
        | crate::ast::ScriptGlobalVar::ScriptVar
        | crate::ast::ScriptGlobalVar::ScriptFn => 0,
        crate::ast::ScriptGlobalVar::Implicit
        | crate::ast::ScriptGlobalVar::EvalVar
        | crate::ast::ScriptGlobalVar::EvalFn => 1 << 8,
    };
    let writerless: i64 = if ctx.ast.script_global_writerless.contains(name) {
        1 << 9
    } else {
        0
    };
    // Bit 10: §9.1.1.4.18 CreateGlobalFunctionBinding rather than
    // CreateGlobalVarBinding — over an existing property the function
    // VALUE wins (the slot already holds it), attributes per the
    // property's configurability.
    let function: i64 = if is_function { 1 << 10 } else { 0 };
    let assigned: i64 = if site == BindSite::WriteAssigned {
        1 << 11
    } else {
        0
    };
    // Bit 12: the binding a [[Set]] creates (§9.1.1.4.6), which a
    // non-extensible object refuses SILENTLY in sloppy code — unlike a
    // `var` declaration's CanDeclareGlobalVar (TypeError).
    let implicit: i64 = if flavor == crate::ast::ScriptGlobalVar::Implicit {
        1 << 12
    } else {
        0
    };
    let Some(repr) = global_cell_kind(&slot_ty) else {
        return;
    };
    let kind: i64 = configurable | writerless | function | assigned | implicit | repr;
    let name_str = ctx.intern_string_literal(name);
    let f = ctx.intrinsics.global_var_bind;
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Call(
            f,
            vec![
                Operand::Value(name_str),
                Operand::Value(ptr),
                Operand::ConstI64(kind),
            ],
        ),
    );
    ctx.emit_throw_check(None);
}

/// The representation word a cell over a global slot of `ty` carries
/// (torajs-dynobj `global_cell::KIND_*`): what the cell reads the
/// slot as. `None` for a slot no cell can read.
pub(crate) fn global_cell_kind(ty: &Type) -> Option<i64> {
    Some(match ty {
        Type::Any => 0,
        Type::I64 | Type::I32 => 1,
        Type::F64 => 2,
        Type::Bool => 3,
        Type::Str => 4,
        t if t.is_refcounted() => 5,
        _ => return None,
    })
}
