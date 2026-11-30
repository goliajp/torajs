//! Member writes whose receiver is not a struct with that field.

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};

/// The receivers whose member write never reaches a struct field:
/// dynamic objects, namespaces, the patched `Promise` statics,
/// `RegExp.lastIndex`, global expandos and bracket-spelled keys on object
/// cells. `None` leaves the write to the struct path.
pub(super) fn try_non_struct_receiver(
    checker: &mut Checker,
    ast: &Ast,
    (obj, obj_ty): (ExprId, &Type),
    field: &str,
    value: ExprId,
    bracket_spelled: bool,
) -> Result<Option<Type>, String> {
    // Member assignment does NOT consume the rhs: ssa_lower's
    // member-store lanes share (slot/bucket +1, source keeps its
    // stake), mirroring the assign-ident contract. The historical consume both leaked the source's
    // stake (props lanes) and loudly rejected legal alias-rhs
    // writes.
    if matches!(*obj_ty, Type::Any | Type::Function(..) | Type::Array(_)) {
        checker.check_dict_write(ast, obj, Some(field), value)?;
        crate::check_stmt_let_decl::held_any::face_class::check_store(
            checker, ast, obj, field, value,
        )?;
        return Ok(Some(Type::Any));
    }
    // A namespace with a runtime singleton is a REAL
    // dynobj — `Math.length = 1` is an
    // ordinary expando write on it, so the store rides the any
    // lanes like every other dynobj write. Namespaces without a
    // minted singleton keep the loud reject (admitting them would
    // only move the same failure into the lowerer).
    if matches!(*obj_ty, Type::Object("Math" | "JSON" | "Reflect")) {
        let _ = checker.type_of(ast, value)?;
        return Ok(Some(Type::Any));
    }
    // §27.2.4 static-slot patch — `Promise.resolve =
    // fn` / `Promise.reject = fn` rides the any lanes into the
    // interned ctor cell's expando dict, the one store the static
    // call sites' patch consult reads back
    // (`ssa_lower_call_promise_resolve`). Only the two CONSULTED
    // names are admitted: an accepted write nobody reads back is a
    // silent-wrong faucet (`Promise.all = fn` would still run the
    // builtin), so every other name keeps the loud reject.
    if matches!(*obj_ty, Type::Object("Promise")) && matches!(field, "resolve" | "reject") {
        let _ = checker.type_of(ast, value)?;
        return Ok(Some(Type::Any));
    }
    if matches!(*obj_ty, Type::RegExp) && field == "lastIndex" {
        let value_ty = checker.type_of(ast, value)?;
        if !matches!(value_ty, Type::Number) {
            return Err(format!(
                "type mismatch assigning to `RegExp.lastIndex`: expected number, got {value_ty:?}"
            ));
        }
        return Ok(Some(Type::Number));
    }
    // EXPANDO on an ECMAScript global object (`Array.myproperty = 1`)
    // → Any: ordinary extensible objects, so the write lands in the
    // singleton's own-entry dict and the matching read comes back out
    // of it via the any-member lane. Restricted to names tr does NOT
    // model, for the same reason the Promise arm above admits exactly
    // two — see `check_type_of_member_global_miss`.
    if crate::check_type_of_member_global_miss::expando_write_admitted(obj_ty, field) {
        let _ = checker.type_of(ast, value)?;
        return Ok(Some(Type::Any));
    }
    // A BRACKET-SPELLED literal key on an OBJECT receiver
    // (`m["a"] = 9`) — see `Ast::index_spelled_props`. §10.1.9.2
    // OrdinarySet puts it in that cell's own bag, which the
    // member-store ladder's catch-all arm has done for every one of
    // these shapes since its write-side twin: the same key
    // spelled dynamically (`m[kd] = 9`) has landed there all along,
    // and so has the `any` spelling. Only the literal was refused,
    // and only by the line below.
    //
    // The list is exactly the shapes whose `any` spelling already
    // stores — asked one by one rather than assumed from the read
    // side's. WeakMap / WeakSet / WeakRef are NOT here: the kernel
    // answers `(wm as any)["z"] = 9` with a TypeError too, so
    // admitting them would only move the compile error to run time,
    // which is what the read side once did. They sit on
    // the same kernel boundary as `m[0] = 9`, and are registered
    // there rather than admitted here.
    //
    // PRIMITIVE receivers stay out for a different reason. `s["a"]
    // = 9` is a strict-mode TypeError in every engine; answering it
    // with a silent success into a Str's bag would trade a
    // compile-time refusal for a wrong answer at run time, which the
    // program cannot detect, unlike the refusal it replaces. A
    // DOT-spelled write stays out too — `m.a = 9` is an error in TS,
    // and that is the posture the read half keeps as well.
    if bracket_spelled
        && matches!(
            obj_ty,
            Type::Map(..)
                | Type::Set
                | Type::MapIter(..)
                | Type::ArrIter
                | Type::RegExp
                | Type::Date
        )
    {
        let _ = checker.type_of(ast, value)?;
        return Ok(Some(Type::Any));
    }
    Ok(None)
}
